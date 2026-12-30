mod lines;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{
    Facts, GROUP, Place, REASON, Reason, ReasonValue, Rule, TextKey, UnclearGroup, What,
    read_records,
};
use letter_mail::{ListCursor, MailScope, MessageId, MessageSummary, ReadStage};

use super::{
    super::{
        attention_state::{Unclear, UnclearEntry, UnclearRow},
        holdings::without_sent,
        start::Start,
    },
    board::BoardReader,
    unclear_order::{LAST_URGENT, rank, sort},
};
use crate::app::triage::Fault;

use lines::{Seen, kind};

/// Lines of Unclear that Now shows. The rest is one more line.
const ON_NOW: usize = 5;
/// Urgent ones that the first look shows.
const AT_FIRST: usize = 12;
/// Urgent ones that Now shows. More of them are a number.
const MOST: usize = 30;
/// Urgent mail without a date ahead stands on Now for so long.
pub(super) const RECENT: TimeDelta = TimeDelta::days(14);
/// Reports that a machine repeats so often stand on one line.
const REPEATED: usize = 3;
/// Rows whose reasons are read. Of the others only the number is told.
const READ: usize = 1000;

impl BoardReader {
    pub(super) fn unclear(&self, total: u64, now: DateTime<Utc>) -> Result<Unclear, Fault> {
        let scope = MailScope::Place {
            account: None,
            place: Place::Unclear,
        };
        let mut messages = self.store.list(&scope, READ)?;
        let is_cut = messages.len() == READ;
        let mut unlisted = 0;
        if let Some(start) = self.start.filter(|_| is_cut) {
            let demands = self.older_demands(&messages)?;
            unlisted = self.count_older(start, &messages, &demands)?;
            messages.extend(demands);
        }
        let mut alike = HashMap::<_, usize>::new();
        for message in messages.iter().filter(|it| now - date(it) <= RECENT) {
            *alike.entry(kind(message)).or_default() += 1;
        }
        let unsent = without_sent(&self.store)?;
        let mut entries: Vec<UnclearEntry> = Vec::new();
        let (mut kept, mut loading, mut oldest) = (0, 0, None);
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
            if waits_for_text(&message) && !analysis.reasons.iter().any(is_demand) {
                kept += 1;
                loading += 1;
                continue;
            }
            let kind = kind(&message);
            let due = analysis.facts.as_ref();
            let due = due.and_then(|facts| next_date(facts, now));
            let mut row = self.unclear_row(message, due, analysis.reasons, &unsent)?;
            row.text = analysis.facts.as_ref().and_then(text_of);
            let seen = Seen {
                is_repeated: alike.get(&kind).is_some_and(|it| *it >= REPEATED),
                is_due: self.is_first_look || now - row.at <= RECENT,
            };
            let group = seen.line_of(&row, analysis.group, analysis.facts.as_ref());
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
        let mut entries = lines::lines(entries);
        sort(&mut entries, now);
        let urgent = entries
            .iter()
            .take_while(|entry| rank(entry, now).0 <= LAST_URGENT);
        let most = if self.is_first_look { AT_FIRST } else { MOST };
        let shown = urgent.count().clamp(ON_NOW, most);
        let all = total;
        let total = self.start.map_or(all, |_| kept + unlisted);
        Ok(Unclear {
            total,
            loading,
            older: all.saturating_sub(total),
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

    /// How many mails behind the listed ones count. Without them the number
    /// would hardly fall while others move up into the list.
    fn count_older(
        &self,
        start: Start,
        listed: &[MessageSummary],
        demands: &[MessageSummary],
    ) -> Result<u64, Fault> {
        let last = listed.iter().map(|message| message.id).min();
        let looked_at: HashSet<_> = demands.iter().map(|message| message.id).collect();
        let mut older = self.store.arrivals_since(start.new_texts_from())?;
        older.retain(|mail| {
            mail.place == Place::Unclear && Some(mail.id) < last && !looked_at.contains(&mail.id)
        });
        let ids: Vec<_> = older.iter().map(|mail| mail.id).collect();
        let groups = self.store.facts_named(&ids, GROUP)?;
        let group_of = |id: &MessageId| -> Option<UnclearGroup> {
            serde_json::from_str(groups.get(id)?.first()?).ok()
        };
        let counted = older
            .iter()
            .filter(|mail| start.counts_unclear(group_of(&mail.id).as_ref(), mail.at));
        Ok(counted.count() as u64)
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
        let at = date(&message);
        let written = self.store.last_exchange(message.id)?.written;
        Ok(UnclearRow {
            awaits_sent,
            id: message.id,
            at,
            answered_at: written.filter(|written| *written > at),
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
            text: None,
        })
    }
}

/// The server has its text, and it was not read yet.
fn waits_for_text(message: &MessageSummary) -> bool {
    message.state.stage == ReadStage::Headers && message.state.uid.is_some()
}

/// A subject may name a loss or a date by itself, and that does not wait.
fn is_demand(reason: &Reason) -> bool {
    matches!(reason.rule, Rule::Loss | Rule::DateAndRequest)
}

fn text_of(facts: &Facts) -> Option<TextKey> {
    let mut prints = facts.prints.iter();
    let print = prints.find(|print| print.is_complete)?;
    Some(print.key.clone())
}

/// The first date ahead, or the first of all when none is.
fn next_date(facts: &Facts, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let counted = facts.text.findings.iter().filter(|finding| finding.counts);
    let dates = counted.filter_map(|finding| match &finding.what {
        What::Deadline(deadline) => deadline.at,
        _ => None,
    });
    let dates: Vec<_> = dates.collect();
    let ahead = dates.iter().filter(|date| **date > now).min();
    ahead.or(dates.iter().min()).copied()
}

pub(super) fn date(message: &MessageSummary) -> DateTime<Utc> {
    message.arrival.at.unwrap_or(message.sent_at)
}
