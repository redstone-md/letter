//! Moves messages, in one command or by copying and erasing, and finds out
//! after an interruption how far that got.

use std::collections::{BTreeMap, HashMap, HashSet};

use letter_core::MessageKey;

use super::{
    plan::takes_labels_off,
    work::{Work, refusal},
};
use crate::{
    domain::{error::MailError, job::ItemOutcome},
    infrastructure::imap::{Command, Copied},
};

impl Work<'_> {
    pub async fn bring(&mut self, to: &str) -> Result<(), MailError> {
        // The validity that `look` noted belongs to the source.
        self.uid_validity_after = None;
        let here = self.found();
        let before = if self.is_retry() && !self.connection.can_move() {
            self.copied_before(&here, to).await?
        } else {
            HashMap::new()
        };
        let open: Vec<u32> = here
            .iter()
            .map(|(_, uid)| *uid)
            .filter(|uid| !before.contains_key(uid))
            .collect();
        let (refused, copied) = self.send(to, open).await?;
        // Part of a refused share may have left all the same.
        let mut left: HashSet<u32> = self.ask_flags(&refused).await?.into_keys().collect();
        let there = |uid| {
            let copy = copied.uids.get(&uid).copied();
            copy.or(before.get(&uid).copied().flatten())
        };
        let mut useless = Vec::new();
        if !self.connection.can_move() {
            let copied: Vec<u32> = here
                .iter()
                .map(|(_, uid)| *uid)
                .filter(|uid| !refused.contains(uid))
                .collect();
            let stuck = self.erase_here(copied).await?;
            useless.extend(stuck.iter().filter_map(|uid| there(*uid)));
            left.extend(stuck);
        }
        self.uid_validity_after = copied.uid_validity;
        for (at, uid) in here {
            self.outcomes[at] = if left.contains(&uid) {
                (ItemOutcome::Refused, None)
            } else {
                (ItemOutcome::Done, there(uid))
            };
        }
        if !useless.is_empty() {
            // The originals may not leave, so their copies would double them.
            self.connection.select(to).await?;
            self.erase_here(useless).await?;
        }
        let missing = self.missing();
        if !missing.is_empty() {
            self.look_there(missing, to).await?;
        }
        self.put_labels_on(to).await
    }

    /// Creates the target when it does not exist yet.
    async fn send(&mut self, to: &str, uids: Vec<u32>) -> Result<(Vec<u32>, Copied), MailError> {
        let command = if self.connection.can_move() {
            Command::Move { to }
        } else {
            Command::Copy { to }
        };
        match self.connection.change(command, &uids).await {
            Ok(copied) => return Ok((Vec::new(), copied)),
            Err(error) => self.refusal = Some(refusal(error)?),
        }
        if let Err(error) = self.connection.status(to).await {
            refusal(error)?;
            self.connection.create_folder(to).await?;
            self.refusal = None;
        }
        self.in_shares(command, uids).await
    }

    /// Messages that left the folder of the step before this try: an earlier
    /// try moved them, or another program did, or they were deleted.
    async fn look_there(&mut self, missing: Vec<usize>, to: &str) -> Result<(), MailError> {
        let uid_validity = match self.connection.select(to).await {
            Ok(uid_validity) => uid_validity,
            Err(error) => {
                refusal(error)?;
                self.give_up_missing(ItemOutcome::Gone);
                return Ok(());
            }
        };
        let mut found = self.find(&missing).await?;
        let taken: Vec<u32> = self.outcomes.iter().filter_map(|(_, uid)| *uid).collect();
        for at in missing {
            let item = &self.step.content.items[at];
            let mut uids = found.remove(&item.key).unwrap_or_default();
            uids.retain(|uid| !taken.contains(uid));
            if uids.is_empty() {
                continue;
            }
            let outcome = match item.uid {
                // It was never moved away, so nothing had to be undone.
                None if !self.is_retry() => ItemOutcome::Unchanged,
                _ => self.done_before(),
            };
            let only = (uids.len() == 1).then(|| uids[0]);
            self.outcomes[at] = (outcome, only);
        }
        self.uid_validity_after = self.uid_validity_after.or(uid_validity);
        self.give_up_missing(ItemOutcome::Gone);
        Ok(())
    }

    /// Originals that an interrupted try has copied and not erased, with the
    /// UIDs of the copies. Message-ID, sender, date, size and arrival have to
    /// be the same, because the original goes for good then.
    async fn copied_before(
        &mut self,
        here: &[(usize, u32)],
        to: &str,
    ) -> Result<HashMap<u32, Option<u32>>, MailError> {
        let uids: Vec<u32> = here.iter().map(|(_, uid)| *uid).collect();
        let originals = self.connection.builds(&uids).await?;
        if let Err(error) = self.connection.select(to).await {
            refusal(error)?;
            self.connection.select(&self.step.content.folder).await?;
            return Ok(HashMap::new());
        }
        let items: Vec<usize> = here.iter().map(|(at, _)| *at).collect();
        let builds = here
            .iter()
            .filter_map(|(at, uid)| {
                let key = self.step.content.items[*at].key.clone();
                Some((key, *originals.get(uid)?))
            })
            .collect();
        let twins = self.find_built(&items, builds).await?;
        let hits: Vec<u32> = twins.values().flatten().copied().collect();
        let mut copies = HashMap::new();
        for share in hits.chunks(500) {
            copies.extend(self.connection.builds(share).await?);
        }
        self.connection.select(&self.step.content.folder).await?;
        let mut found = HashMap::new();
        for (at, uid) in here {
            let key: &MessageKey = &self.step.content.items[*at].key;
            let build = originals.get(uid);
            let alike: Vec<u32> = twins
                .get(key)
                .into_iter()
                .flatten()
                .filter(|twin| build.is_some() && copies.get(twin) == build)
                .copied()
                .collect();
            if !alike.is_empty() {
                let only = (alike.len() == 1).then(|| alike[0]);
                found.insert(*uid, only);
            }
        }
        Ok(found)
    }

    /// Gmail takes all labels off in the trash and in spam, so a message that
    /// returns from there gets them back.
    async fn put_labels_on(&mut self, to: &str) -> Result<(), MailError> {
        let content = &self.step.content;
        let labelled: Vec<usize> = (0..content.items.len())
            .filter(|at| {
                self.outcomes[*at].0 == ItemOutcome::Done
                    && content.items[*at].is_waiting()
                    && !content.items[*at].labels_before.is_empty()
            })
            .collect();
        let target = self.store.folder_named(&content.account, to)?;
        if labelled.is_empty() || target.is_none_or(|(_, role)| takes_labels_off(role)) {
            return Ok(());
        }
        self.connection.select(to).await?;
        let unnumbered: Vec<usize> = labelled
            .iter()
            .filter(|at| self.outcomes[**at].1.is_none())
            .copied()
            .collect();
        let found = self.find(&unnumbered).await?;
        let mut labels = BTreeMap::<&str, Vec<u32>>::new();
        for at in labelled {
            let item = &content.items[at];
            let sought = || found.get(&item.key).and_then(|uids| uids.first().copied());
            if let Some(uid) = self.outcomes[at].1.or_else(sought) {
                for label in &item.labels_before {
                    labels.entry(label).or_default().push(uid);
                }
            }
        }
        for (name, uids) in labels {
            // The message is back; a label that the server refuses is told in
            // the journal and changes nothing about that.
            self.in_shares(Command::Label { name, on: true }, uids)
                .await?;
        }
        Ok(())
    }
}
