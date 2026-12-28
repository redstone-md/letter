//! Changes messages where they are: marks, labels, deletion for ever.

use super::work::Work;
use crate::{
    domain::{
        error::MailError,
        job::{Flag, ItemOutcome},
    },
    infrastructure::imap::Command,
};

impl Work<'_> {
    pub async fn mark(&mut self, flag: Flag, on: bool) -> Result<(), MailError> {
        let name = match flag {
            Flag::Seen => "\\Seen",
            Flag::Flagged => "\\Flagged",
        };
        let is_on = |(seen, flagged): &(bool, bool)| match flag {
            Flag::Seen => *seen,
            Flag::Flagged => *flagged,
        };
        self.give_up_missing(ItemOutcome::Gone);
        let mut open = Vec::new();
        for (at, uid) in self.found() {
            if self.flags.get(&uid).map(is_on) == Some(on) {
                self.outcomes[at].0 = self.done_before();
            } else {
                open.push(uid);
            }
        }
        let command = Command::Flag { name, on };
        let (refused, _) = self.in_shares(command, open.clone()).await?;
        for uid in &open {
            let flags = self.flags.entry(*uid).or_default();
            match flag {
                Flag::Seen => flags.0 = on,
                Flag::Flagged => flags.1 = on,
            }
        }
        // Some of a refused share may have been marked before the refusal.
        let now = self.ask_flags(&refused).await?;
        for uid in &refused {
            match now.get(uid) {
                Some(flags) => self.flags.insert(*uid, *flags),
                None => self.flags.remove(uid),
            };
        }
        for (at, uid) in self.found() {
            self.outcomes[at].0 = match self.flags.get(&uid).map(is_on) {
                Some(now) if now == on => ItemOutcome::Done,
                Some(_) => ItemOutcome::Refused,
                None => ItemOutcome::Gone,
            };
        }
        Ok(())
    }

    pub async fn label(&mut self, name: &str, on: bool) -> Result<(), MailError> {
        self.give_up_missing(ItemOutcome::Gone);
        let open = self.found();
        let uids = open.iter().map(|(_, uid)| *uid).collect();
        let command = Command::Label { name, on };
        let (refused, _) = self.in_shares(command, uids).await?;
        for (at, uid) in open {
            self.outcomes[at] = if refused.contains(&uid) {
                (ItemOutcome::Refused, None)
            } else {
                (ItemOutcome::Done, Some(uid))
            };
        }
        Ok(())
    }

    pub async fn erase(&mut self) -> Result<(), MailError> {
        self.give_up_missing(if self.is_retry() {
            ItemOutcome::Done
        } else {
            ItemOutcome::Gone
        });
        let open = self.found();
        let uids = open.iter().map(|(_, uid)| *uid).collect();
        let (refused, _) = self.in_shares(Command::Erase, uids).await?;
        let left = self.ask_flags(&refused).await?;
        for (at, uid) in open {
            self.outcomes[at].0 = if left.contains_key(&uid) {
                ItemOutcome::Refused
            } else {
                ItemOutcome::Done
            };
        }
        Ok(())
    }
}
