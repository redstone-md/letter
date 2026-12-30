//! Puts the journal together from the logs of jobs, decisions, letters and
//! programs, and from the places of the mail that arrived.

mod acts;
mod arrivals;
mod letters;
mod newsletters;

use std::{cell::OnceCell, collections::HashMap, sync::Arc};

use chrono::{DateTime, NaiveDate, Utc};
use letter_accounts::AccountId;
use letter_core::MessageKey;
use letter_mail::{MailFolder, MailStore, MessageId, MessageSummary};
use letter_work::WorkStore;

use super::entry::{Entry, Journal, Period};
use crate::shared::calendar::start_of;

/// More acts than this do not fit on a page that anybody reads.
const ACTS: usize = 5_000;

pub struct JournalReader {
    pub store: Arc<MailStore>,
    pub work: Arc<WorkStore>,
    /// For the names of folders that are no standard ones.
    pub folders: Vec<MailFolder>,
    pub now: DateTime<Utc>,
    /// The names of newsletters by their list, once one of them is asked for.
    pub newsletters: OnceCell<HashMap<String, String>>,
}

/// What of the journal is asked for.
pub struct Extent {
    pub period: Period,
    pub today: NaiveDate,
    pub account: Option<AccountId>,
}

impl Extent {
    fn first_day(&self) -> NaiveDate {
        self.period.begin(self.today)
    }

    fn since(&self) -> DateTime<Utc> {
        start_of(self.first_day())
    }

    /// Whether something of these mailboxes belongs into it.
    fn holds(&self, accounts: &[AccountId]) -> bool {
        self.account
            .as_ref()
            .is_none_or(|account| accounts.contains(account))
    }
}

impl JournalReader {
    pub fn read(&self, extent: &Extent) -> anyhow::Result<Journal> {
        let (mut entries, has_more_jobs) = self.jobs(extent)?;
        let (decided, has_more_decisions) = self.decisions(extent)?;
        entries.extend(decided);
        entries.extend(self.letters(extent)?);
        entries.extend(self.newsletters_left(extent)?);
        entries.extend(self.programs(extent)?);
        let (sum, arrived) = self.arrivals(extent)?;
        entries.extend(arrived);
        entries.sort_by(|one, other| (one.by, other.at).cmp(&(other.by, one.at)));
        Ok(Journal {
            sum,
            entries,
            is_cut: has_more_jobs || has_more_decisions,
        })
    }

    /// The newest copy of a mail, when it is still here.
    fn mail(&self, key: &MessageKey) -> anyhow::Result<Option<MessageSummary>> {
        let ids = self.store.ids_of(key)?;
        let newest: Vec<MessageId> = ids.last().copied().into_iter().collect();
        Ok(self.store.rows_of(&newest)?.pop())
    }

    /// Entries without what an account filter rules out.
    fn held(extent: &Extent, entries: Vec<Entry>) -> Vec<Entry> {
        let mut entries = entries;
        entries.retain(|entry| extent.holds(&entry.accounts));
        entries
    }
}
