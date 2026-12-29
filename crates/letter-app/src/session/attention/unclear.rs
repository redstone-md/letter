use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{
    Facts, Place, REASON, Reason, ReasonValue, TextKey, UnclearGroup, What, read_records,
};
use letter_mail::{ListCursor, MailScope, MessageSummary};

use super::{
    super::{
        attention_state::{Unclear, UnclearEntry, UnclearRow},
        holdings::without_sent,
        now_list::first_words,
        start::Start,
    },
    board::BoardReader,
    unclear_order::rank,
};
use crate::app::triage::Fault;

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
/// Rows whose reasons are read. The number of all of them is exact anyway.
const READ: usize = 1000;

impl BoardReader {
    pub(super) fn unclear(&self, total: u64, now: DateTime<Utc>) -> Result<Unclear, Fault> {
        let scope = MailScope::Place {
            account: None,
            place: Place::Unclear,
        };
        let mut messages = self.store.list(&scope, READ)?;
        let listed = messages.len() as u64;
        if self.start.is_some() && messages.len() == READ {
            messages.extend(self.older_demands(&messages)?);
        }
        let mut alike = HashMap::<_, usize>::new();
        for message in messages.iter().filter(|it| now - date(it) <= RECENT) {
            *alike.entry(kind(message)).or_default() += 1;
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
            // Each of these may be the one mail that matters today.
            let is_due = self.is_first_look || now - date(&message) <= RECENT;
            let is_repeated = alike.get(&kind(&message)).is_some_and(|it| *it >= REPEATED);
            let is_apart = |group: &UnclearGroup| {
                *group == UnclearGroup::UnconfirmedUrgent && is_due && !is_repeated
            };
            let group = analysis.group.filter(|group| !is_apart(group));
            let due = analysis.facts.as_ref().and_then(first_date);
            let text = analysis.facts.as_ref().and_then(text_of);
            let mut row = self.unclear_row(message, due, analysis.reasons, &unsent)?;
            row.text = text;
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
        let mut entries: Vec<_> = entries.into_iter().flat_map(by_text).collect();
        entries.sort_by_key(|entry| rank(entry, now));
        let urgent = entries.iter().take_while(|entry| rank(entry, now).0 < 5);
        let most = if self.is_first_look { AT_FIRST } else { MOST };
        let shown = urgent.count().clamp(ON_NOW, most);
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

/// Mail of one sender whose subjects begin alike.
fn kind(message: &MessageSummary) -> (String, Vec<String>) {
    (message.from.email.clone(), first_words(&message.subject))
}

/// A text that came once must not go with one that came a hundred times: the
/// hundred are settled with one press. So each repeated text gets a line of its
/// own, and those that came once share theirs.
fn by_text(mut entry: UnclearEntry) -> Vec<UnclearEntry> {
    let is_of_new = matches!(
        entry.group,
        Some(UnclearGroup::FirstSeen(_) | UnclearGroup::NewServices)
    );
    let mut lines = Vec::new();
    if is_of_new {
        let mut texts: Vec<(TextKey, Vec<UnclearRow>)> = Vec::new();
        let mut unknown = Vec::new();
        for row in entry.rows {
            let Some(text) = row.text.clone() else {
                unknown.push(row);
                continue;
            };
            match texts.iter_mut().find(|(known, _)| *known == text) {
                Some((_, rows)) => rows.push(row),
                None => texts.push((text, vec![row])),
            }
        }
        let (once, repeated): (Vec<_>, Vec<_>) =
            texts.into_iter().partition(|(_, rows)| rows.len() == 1);
        entry.rows = once.into_iter().flat_map(|(_, rows)| rows).collect();
        entry.rows.extend(unknown);
        entry.rows.sort_by_key(|row| std::cmp::Reverse(row.id));
        lines.extend(repeated.into_iter().map(|(text, rows)| UnclearEntry {
            group: Some(UnclearGroup::Text(text)),
            rows,
        }));
    }
    // A group of one is that row.
    if entry.rows.len() == 1 {
        entry.group = None;
    }
    if !entry.rows.is_empty() {
        lines.insert(0, entry);
    }
    lines
}

fn text_of(facts: &Facts) -> Option<TextKey> {
    let mut prints = facts.prints.iter();
    let print = prints.find(|print| print.is_complete)?;
    Some(print.key.clone())
}

fn first_date(facts: &Facts) -> Option<DateTime<Utc>> {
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

#[cfg(test)]
mod tests {
    use letter_accounts::AccountId;
    use letter_attention::MessageKey;
    use letter_mail::MessageId;

    use super::*;

    fn row(id: i64, text: &str) -> UnclearRow {
        UnclearRow {
            awaits_sent: false,
            id: MessageId(id),
            key: MessageKey::gmail(AccountId::from_address("a@example.com"), id as u64),
            account: AccountId::from_address("a@example.com"),
            who: String::new(),
            address: String::new(),
            subject: String::new(),
            preview: String::new(),
            at: DateTime::UNIX_EPOCH,
            is_read: false,
            due: None,
            reasons: Vec::new(),
            answered_at: None,
            text: Some(TextKey(text.into())),
            is_deleted_elsewhere: false,
        }
    }

    /// One press settles a line, so a warning that came once must not be in the
    /// line of a report that came a hundred times.
    #[test]
    fn a_text_that_came_once_is_not_in_the_line_of_a_repeated_one() {
        let texts = ["report", "warning", "report", "invoice", "report"];
        let rows = texts.iter().zip((1..=5).rev());
        let entry = UnclearEntry {
            group: Some(UnclearGroup::NewServices),
            rows: rows.map(|(text, id)| row(id, text)).collect(),
        };
        let lines = by_text(entry);
        let lines = lines.iter().map(|line| {
            let texts = line.rows.iter().filter_map(|row| row.text.as_ref());
            (
                line.group.clone(),
                texts.map(|text| text.0.as_str()).collect(),
            )
        });
        let lines: Vec<(_, Vec<_>)> = lines.collect();
        let report = UnclearGroup::Text(TextKey("report".into()));
        assert_eq!(
            lines,
            [
                (Some(UnclearGroup::NewServices), vec!["warning", "invoice"]),
                (Some(report), vec!["report"; 3]),
            ]
        );
    }
}
