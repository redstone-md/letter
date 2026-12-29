use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{
    Facts, Place, REASON, Reason, ReasonValue, UnclearGroup, What, read_records,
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
};
use crate::app::triage::Fault;

/// Lines of Unclear that Now shows. The rest is one more line.
const ON_NOW: usize = 5;
/// Urgent ones that the first look shows.
const AT_FIRST: usize = 12;
/// Urgent ones that Now shows. More of them are a number.
const MOST: usize = 30;
/// Urgent mail without a date ahead stands on Now for so long.
const RECENT: TimeDelta = TimeDelta::days(14);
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
            // A guard that writes for every ban has a text for every machine.
            let group = match (group, &analysis.facts) {
                (Some(UnclearGroup::Text(_)), Some(facts)) if is_repeated => {
                    Some(UnclearGroup::FirstSeen(facts.sender.party.clone()))
                }
                (group, _) => group,
            };
            let due = analysis.facts.as_ref();
            let due = due.and_then(|facts| next_date(facts, now));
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
        })
    }
}

/// First a confirmed sender, and the news of one that matters: dates ahead, the
/// nearest first, then what is urgent. Then the dates of others, what a
/// confirmed sender says for the first time, other urgent mail of these days,
/// what was urgent before, and the rest. Forgers write of urgent things every
/// day, so their mail stands behind. Among each other the newest stay first.
fn rank(entry: &UnclearEntry, now: DateTime<Utc>) -> (u8, Option<DateTime<Utc>>) {
    let is_confirmed = entry.rows.iter().any(UnclearRow::is_confirmed);
    let is_trusted = is_confirmed || entry.rows.iter().any(UnclearRow::is_news_of_known);
    let is_pressing = entry.is_pressing();
    let dates = entry.rows.iter().filter_map(|row| row.due);
    if let Some(next) = dates.filter(|due| *due > now).min()
        && (is_confirmed || is_pressing)
    {
        return (if is_trusted { 0 } else { 2 }, Some(next));
    }
    let is_recent = entry.rows.iter().any(|row| now - row.at <= RECENT);
    let is_new = is_confirmed && entry.rows.iter().any(UnclearRow::says_something_new);
    let rank = match (is_pressing, is_recent) {
        (true, true) if is_trusted => 1,
        (false, true) if is_new && entry.group.is_none() => 3,
        (true, true) => 4,
        (true, false) => 5,
        _ => 6,
    };
    (rank, None)
}

/// Mail of one sender whose subjects begin alike.
fn kind(message: &MessageSummary) -> (String, Vec<String>) {
    (message.from.email.clone(), first_words(&message.subject))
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

#[cfg(test)]
mod tests {
    use letter_attention::{MessageKey, Rule};
    use letter_mail::MessageId;

    use super::*;

    fn entry(due: Option<i64>, reasons: &[(Rule, ReasonValue)]) -> UnclearEntry {
        let now = DateTime::UNIX_EPOCH;
        let account = AccountId::from_address("me@example.org");
        let reasons = reasons.iter().map(|(rule, value)| Reason {
            rule: *rule,
            value: value.clone(),
            source: None,
        });
        let row = UnclearRow {
            awaits_sent: false,
            id: MessageId(1),
            key: MessageKey::gmail(account.clone(), 1),
            account,
            who: String::new(),
            address: String::new(),
            subject: String::new(),
            preview: String::new(),
            at: now,
            is_read: false,
            due: due.map(|days| now + TimeDelta::days(days)),
            reasons: reasons.collect(),
            is_deleted_elsewhere: false,
        };
        UnclearEntry {
            group: None,
            rows: vec![row],
        }
    }

    /// Seen on Now: a registrar with the last day of a domain stood behind
    /// thirty warnings of nobody in particular.
    #[test]
    fn a_confirmed_sender_stands_above_urgent_words_of_strangers() {
        use ReasonValue::{AsksQuestion, FirstMail, NeverSentBefore, SenderNotConfirmed};
        let registrar = entry(Some(3), &[(Rule::NotUnderstood, NeverSentBefore)]);
        let host = entry(None, &[(Rule::NewText, NeverSentBefore)]);
        let own_machine = entry(
            None,
            &[
                (Rule::Loss, SenderNotConfirmed),
                (Rule::NewText, NeverSentBefore),
            ],
        );
        let person = entry(None, &[(Rule::NotUnderstood, AsksQuestion)]);
        let forger = [(Rule::Loss, SenderNotConfirmed)];
        let dated = entry(Some(1), &forger);
        let undated = entry(None, &forger);
        let greeting = entry(None, &[(Rule::Sender, FirstMail)]);

        let rank = |entry: &UnclearEntry| rank(entry, DateTime::UNIX_EPOCH);
        let ranks = [&registrar, &own_machine, &dated, &host, &undated, &greeting].map(rank);
        assert!(ranks.is_sorted(), "{ranks:?}");
        assert!(ranks.windows(2).all(|pair| pair[0] != pair[1]));
        assert_eq!(rank(&person), rank(&host));
    }
}
