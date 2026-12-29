//! Moves messages, in one command or by copying and erasing, and finds out
//! after an interruption how far that got.

use std::collections::{BTreeMap, HashMap, HashSet};

use letter_core::MessageKey;

use super::{
    plan::takes_labels_off,
    work::{Work, refusal},
};
use crate::{
    application::off_thread::with_store,
    domain::{
        error::MailError,
        job::{Departure, ItemOutcome},
    },
    infrastructure::imap::{Command, Copied},
};

impl Work<'_> {
    pub async fn bring(&mut self, to: &str) -> Result<(), MailError> {
        // The validity that `look` noted belongs to the source.
        self.uid_validity_after = None;
        let here = self.found();
        let before = if self.step.went_out && !self.connection.can_move() {
            self.copied_before(&here, to).await?
        } else {
            HashMap::new()
        };
        let open: Vec<u32> = here
            .iter()
            .map(|(_, uid)| *uid)
            .filter(|uid| !before.contains_key(uid))
            .collect();
        if !here.is_empty() && !self.step.went_out {
            let departure = self.departure(&here, to).await?;
            self.depart(departure).await?;
        }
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

    /// What a later try needs to tell its messages in the target from others.
    async fn departure(&mut self, here: &[(usize, u32)], to: &str) -> Result<Departure, MailError> {
        let is_nameless = |at: usize| {
            let key = &self.step.content.items[at].key;
            key.gmail_id().is_none() && !key.has_message_id()
        };
        let nameless: Vec<(usize, u32)> = here
            .iter()
            .filter(|(at, _)| is_nameless(*at))
            .copied()
            .collect();
        let uids: Vec<u32> = nameless.iter().map(|(_, uid)| *uid).collect();
        let builds = self.connection.builds(&uids).await?;
        let known = nameless.into_iter();
        Ok(Departure {
            builds: known
                .filter_map(|(at, uid)| Some((at, *builds.get(&uid)?)))
                .collect(),
            target_next: self.next_in(to).await?,
        })
    }

    async fn next_in(&mut self, to: &str) -> Result<Option<u32>, MailError> {
        let asked = match self.connection.status(to).await {
            Ok(status) => status.and_then(|status| status.uid_next),
            Err(error) => {
                refusal(error)?;
                // It does not exist yet, so all that will be in it is ours.
                return Ok(Some(1));
            }
        };
        if asked.is_some() {
            return Ok(asked);
        }
        let opened = self.connection.enter(to).await?.uid_next;
        self.connection.select(&self.step.content.folder).await?;
        Ok(opened)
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
        let taken: HashSet<u32> = self.outcomes.iter().filter_map(|(_, uid)| *uid).collect();
        let content = &self.step.content;
        let mut alike = HashMap::<&MessageKey, Vec<usize>>::new();
        for at in missing {
            alike.entry(&content.items[at].key).or_default().push(at);
        }
        for (key, items) in alike {
            let mut uids = found.remove(key).unwrap_or_default();
            uids.retain(|uid| !taken.contains(uid));
            let next = self.step.target_next.unwrap_or_default();
            let is_ours = self.step.went_out && uids.iter().any(|uid| *uid >= next);
            if is_ours {
                uids.retain(|uid| *uid >= next);
            }
            // With too many, nobody can say which are meant.
            let has_numbers = uids.len() <= items.len();
            for (at, uid) in items.into_iter().zip(uids) {
                let outcome = if is_ours {
                    ItemOutcome::Done
                } else if content.items[at].uid.is_none() && !self.step.went_out {
                    // It was never moved away, so nothing had to be undone.
                    ItemOutcome::Unchanged
                } else {
                    ItemOutcome::ChangedElsewhere
                };
                self.outcomes[at] = (outcome, has_numbers.then_some(uid));
            }
        }
        self.uid_validity_after = self.uid_validity_after.or(uid_validity);
        self.give_up_missing(ItemOutcome::Gone);
        Ok(())
    }

    /// Originals that an interrupted try has copied and not erased, with the
    /// UIDs of the copies. A copy that was in the target before does not count,
    /// and none does when nobody knows which those are. Message-ID, sender,
    /// date, size and arrival have to be the same, because the original goes
    /// for good then.
    async fn copied_before(
        &mut self,
        here: &[(usize, u32)],
        to: &str,
    ) -> Result<HashMap<u32, Option<u32>>, MailError> {
        let Some(next) = self.step.target_next else {
            return Ok(HashMap::new());
        };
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
                .filter(|twin| **twin >= next && build.is_some() && copies.get(twin) == build)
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
        if labelled.is_empty() {
            return Ok(());
        }
        let (account, name) = (content.account.clone(), to.to_owned());
        let target = with_store(self.store, move |store| store.folder_named(&account, &name));
        if target.await?.is_none_or(|(_, role)| takes_labels_off(role)) {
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
