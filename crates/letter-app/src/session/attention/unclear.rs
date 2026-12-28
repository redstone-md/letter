use std::collections::HashSet;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{
    Facts, Place, REASON, Reason, ReasonValue, UnclearGroup, What, read_records,
};
use letter_mail::{ListCursor, MailScope, MessageSummary};

use super::{
    super::{
        attention_state::{Unclear, UnclearEntry, UnclearRow},
        holdings::without_sent,
        start::Start,
    },
    board::BoardReader,
};
use crate::app::triage::Fault;

/// Lines of Unclear that Now shows. The rest is one more line.
const ON_NOW: usize = 5;
/// Urgent ones that the first look shows.
const AT_FIRST: usize = 12;
/// Rows whose reasons are read. The number of all of them is exact anyway.
const READ: usize = 1000;

impl BoardReader {
    pub(super) fn unclear(&self, total: u64) -> Result<Unclear, Fault> {
        let scope = MailScope::Place {
            account: None,
            place: Place::Unclear,
        };
        let mut messages = self.store.list(&scope, READ)?;
        let listed = messages.len() as u64;
        if self.start.is_some() && messages.len() == READ {
            messages.extend(self.older_demands(&messages)?);
        }
        let unsent = without_sent(&self.store)?;
        let mut entries: Vec<UnclearEntry> = Vec::new();
        let (mut kept, mut oldest) = (0, None);
        let ids: Vec<_> = messages.iter().map(|message| message.id).collect();
        let mut facts = self.store.facts_of(&ids)?;
        for message in messages {
            let analysis = read_records(&facts.remove(&message.id).unwrap_or_default());
            let is_unread = !message.state.seen;
            if self
                .start
                .is_some_and(|start| !start.keeps_unclear(&analysis, date(&message), is_unread))
            {
                continue;
            }
            let is_apart = |group: &UnclearGroup| {
                self.is_first_look && *group == UnclearGroup::UnconfirmedUrgent
            };
            let group = analysis.group.filter(|group| !is_apart(group));
            let due = analysis.facts.as_ref().and_then(first_date);
            let row = self.unclear_row(message, due, analysis.reasons, &unsent)?;
            kept += 1;
            oldest = Some(row.at);
            let standing = entries
                .iter_mut()
                .find(|entry| group.is_some() && entry.group == group);
            match standing {
                Some(entry) => entry.rows.push(row),
                None => entries.push(UnclearEntry {
                    group,
                    rows: vec![row],
                }),
            }
        }
        // A group of one is that row.
        for entry in &mut entries {
            if entry.rows.len() == 1 {
                entry.group = None;
            }
        }
        // Among each other the newest stay first.
        entries.sort_by_key(|entry| !entry.is_pressing());
        let mut shown = ON_NOW;
        if self.is_first_look {
            let pressing = entries.iter().take_while(|entry| entry.is_pressing());
            shown = pressing.count().clamp(ON_NOW, AT_FIRST);
        }
        let total = match self.start {
            None => total,
            // Recent mail beyond what was looked at counts as well.
            Some(start) => kept + self.unclear_since(start)?.saturating_sub(listed),
        };
        Ok(Unclear {
            total,
            entries,
            oldest,
            shown,
        })
    }

    /// Behind a thousand new texts an old ticket must not be lost: it is not
    /// counted among the rest, so nobody would ever hear of it.
    fn older_demands(&self, listed: &[MessageSummary]) -> Result<Vec<MessageSummary>, Fault> {
        let Some(last) = listed.last() else {
            return Ok(Vec::new());
        };
        let words = [r#""rule":"loss""#, r#""rule":"date_and_request""#];
        let cursor = ListCursor::below(last);
        let demands = (REASON, words);
        Ok(self
            .store
            .list_saying(Place::Unclear, cursor, demands, READ)?)
    }

    fn unclear_since(&self, start: Start) -> Result<u64, Fault> {
        let recent = self.store.arrivals_since(start.unclear_from())?;
        let unclear = recent.iter().filter(|mail| mail.place == Place::Unclear);
        Ok(unclear.count() as u64)
    }

    fn unclear_row(
        &self,
        message: MessageSummary,
        due: Option<DateTime<Utc>>,
        mut reasons: Vec<Reason>,
        unsent: &HashSet<AccountId>,
    ) -> Result<UnclearRow, Fault> {
        let is_first = |reason: &Reason| reason.value == ReasonValue::FirstMail;
        let awaits_sent = unsent.contains(&message.account) && reasons.iter().any(is_first);
        if awaits_sent {
            reasons.retain(|reason| !is_first(reason));
        }
        Ok(UnclearRow {
            awaits_sent,
            id: message.id,
            at: date(&message),
            is_deleted_elsewhere: self.store.is_lost(message.id)?,
            key: message.key,
            account: message.account,
            who: message.from.display_name().to_owned(),
            address: message.from.email,
            subject: message.subject,
            preview: message.preview,
            is_read: message.state.seen,
            due,
            reasons,
        })
    }
}

fn first_date(facts: &Facts) -> Option<DateTime<Utc>> {
    let counted = facts.text.findings.iter().filter(|finding| finding.counts);
    let dates = counted.filter_map(|finding| match &finding.what {
        What::Deadline(deadline) => deadline.at,
        _ => None,
    });
    dates.min()
}

pub(super) fn date(message: &MessageSummary) -> DateTime<Utc> {
    message.arrival.at.unwrap_or(message.sent_at)
}
