//! Changes messages where they are: marks, labels, deletion for ever.

use std::collections::HashSet;

use super::work::{Work, refusal};
use crate::{
    domain::{
        error::MailError,
        job::{Departure, Flag, ItemOutcome},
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
        if !open.is_empty() {
            self.depart(Departure::default()).await?;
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
        if !open.is_empty() {
            self.depart(Departure::default()).await?;
        }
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
        self.give_up_missing(if self.step.went_out {
            ItemOutcome::Done
        } else {
            ItemOutcome::Gone
        });
        let open = self.found();
        if !open.is_empty() {
            self.depart(Departure::default()).await?;
        }
        let uids = open.iter().map(|(_, uid)| *uid).collect();
        let left = self.erase_here(uids).await?;
        for (at, uid) in open {
            self.outcomes[at].0 = if left.contains(&uid) {
                ItemOutcome::Refused
            } else {
                ItemOutcome::Done
            };
        }
        Ok(())
    }

    /// Erases messages of the open folder and returns those that are still
    /// there. Some servers say yes to a user who may not erase and do nothing,
    /// so the folder is looked at in any case.
    pub async fn erase_here(&mut self, uids: Vec<u32>) -> Result<HashSet<u32>, MailError> {
        self.in_shares(Command::Erase, uids.clone()).await?;
        let left: Vec<u32> = self.ask_flags(&uids).await?.into_keys().collect();
        // Or the next program that tidies up would erase them.
        let unmark = Command::Flag {
            name: "\\Deleted",
            on: false,
        };
        if let Err(error) = self.connection.change(unmark, &left).await {
            refusal(error)?;
        }
        if !left.is_empty() && self.refusal.is_none() {
            self.refusal = Some("the server did not erase the messages".into());
        }
        Ok(left.into_iter().collect())
    }
}
