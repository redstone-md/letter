//! What an act would do, line by line, before it is carried out.

mod sorter;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};

use letter_accounts::AccountId;
use letter_mail::MessageId;

pub use sorter::Sorter;

use super::act::BulkAct;

/// Mails that belong together in a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Newsletters, offers and social networks.
    Bulk,
    /// Notices that the user or their habits made quiet.
    Quiet,
    /// Machines and services.
    Notices,
    /// Shops, travel, bills.
    Money,
    /// Codes and sign-ins.
    Security,
    People,
    /// What the user wrote.
    Own,
    /// Not sorted yet, or of no known kind.
    Rest,
}

/// Why mails are left out unless the user takes them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Guard {
    /// They belong to something that waits for the user.
    Case,
    /// Their text is still on its way, so nobody has looked at them.
    Unread,
    /// The same, but the server says that they went to many.
    UnreadBulk,
    /// Letter does not know what they want.
    Unclear,
    /// They were put away and come back.
    Later,
    Starred,
    /// From people the user has written to.
    Known,
    /// An important organisation wrote something nobody decided about.
    Undecided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sort {
    Takes(Group),
    Leaves(Guard),
}

/// Senders and how many mails they have in a line.
pub type Senders = Vec<(String, u64)>;

/// One line of the plan, with a tick of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanLine {
    pub sort: Sort,
    /// In the order of the list.
    pub ids: Vec<MessageId>,
    pub is_taken: bool,
    pub accounts: BTreeMap<AccountId, u64>,
    /// The busiest first.
    pub senders: Senders,
}

impl PlanLine {
    pub fn count(&self) -> u64 {
        self.ids.len() as u64
    }

    pub fn is_guarded(&self) -> bool {
        matches!(self.sort, Sort::Leaves(_))
    }
}

/// The mails stand fixed from the moment the plan opens: what arrives
/// meanwhile is no part of it.
#[derive(Debug, Clone)]
pub struct Plan {
    pub act: BulkAct,
    /// Those that are as wanted already, and need nothing.
    pub already: u64,
    /// Those that no longer exist here.
    pub gone: u64,
    pub lines: Vec<PlanLine>,
}

impl Plan {
    pub fn toggle(&mut self, line: usize) {
        if let Some(line) = self.lines.get_mut(line) {
            line.is_taken = !line.is_taken;
        }
    }

    /// Mails that get their place once Letter has read them.
    pub fn unread(&self) -> u64 {
        let is_unread = |line: &&PlanLine| {
            matches!(line.sort, Sort::Leaves(Guard::Unread | Guard::UnreadBulk)) && !line.is_taken
        };
        let unread = self.lines.iter().filter(is_unread);
        unread.map(PlanLine::count).sum()
    }

    fn taken(&self) -> impl Iterator<Item = &PlanLine> {
        self.lines.iter().filter(|line| line.is_taken)
    }

    /// How many mails would change.
    pub fn count(&self) -> u64 {
        self.taken().map(PlanLine::count).sum()
    }

    /// How many are left out because of a guard.
    pub fn kept(&self) -> u64 {
        let guarded = self.lines.iter().filter(|line| line.is_guarded());
        guarded
            .filter(|line| !line.is_taken)
            .map(PlanLine::count)
            .sum()
    }

    /// The mailboxes that would change, the one with most mails first.
    pub fn accounts(&self) -> Vec<(AccountId, u64)> {
        let mut counts = BTreeMap::<&AccountId, u64>::new();
        for (account, count) in self.taken().flat_map(|line| &line.accounts) {
            *counts.entry(account).or_default() += count;
        }
        let mut accounts: Vec<_> = counts
            .into_iter()
            .map(|(account, count)| (account.clone(), count))
            .collect();
        accounts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        accounts
    }

    /// The mails to change, in the order in which they stood.
    pub fn chosen(&self) -> Vec<MessageId> {
        let mut chosen: Vec<_> = self.taken().flat_map(|line| line.ids.clone()).collect();
        chosen.sort_unstable_by(|one, other| other.cmp(one));
        chosen
    }

    /// The same when the user said yes a while after the plan was made: `now`
    /// is the plan of that moment for the same mails. A mail that got a guard
    /// since then, or another one, stays where it is. Also how many those are.
    pub fn chosen_still(&self, now: &Self) -> (Vec<MessageId>, u64) {
        let mut chosen = self.chosen();
        let before = chosen.len();
        let guarded = now.lines.iter().filter(|line| line.is_guarded());
        let kept: HashSet<_> = guarded
            .flat_map(|line| {
                let agreed = self.taken().find(|known| known.sort == line.sort);
                let agreed: HashSet<_> = agreed.into_iter().flat_map(|it| &it.ids).collect();
                line.ids.iter().filter(move |id| !agreed.contains(id))
            })
            .collect();
        chosen.retain(|id| !kept.contains(id));
        let kept = before - chosen.len();
        (chosen, kept as u64)
    }
}
