//! What stands first in Unclear.

use chrono::{DateTime, Utc};

use super::unclear::RECENT;
use crate::session::attention_state::{UnclearEntry, UnclearRow};

/// The last rank that Now shows beyond its first lines.
pub(super) const LAST_URGENT: u8 = 7;

/// Puts the weightiest line first, and in each line its weightiest mail: only
/// that one is named beside the number of all. Among each other the newest stay
/// first.
pub(super) fn sort(entries: &mut [UnclearEntry], now: DateTime<Utc>) {
    for entry in &mut *entries {
        let is_alone = entry.group.is_none();
        entry.rows.sort_by_key(|row| rank_of(row, is_alone, now));
    }
    entries.sort_by_key(|entry| rank(entry, now));
}

/// A line stands where its best mail would stand.
pub(super) fn rank(entry: &UnclearEntry, now: DateTime<Utc>) -> (u8, Option<DateTime<Utc>>) {
    let is_alone = entry.group.is_none();
    let ranks = entry.rows.iter().map(|row| rank_of(row, is_alone, now));
    ranks.min().unwrap_or((u8::MAX, None))
}

/// First what a confirmed sender, or one that matters, says of a date ahead, the
/// nearest first, or of a loss. Then what is unlike all their earlier mail,
/// which can be checked, and what the small reader noticed, which is often
/// wrong. Then the rest: dates of others, first texts of confirmed senders,
/// losses and guesses in mail of others, what was urgent before, and all else.
/// Forgers write of urgent things every day, so their mail stands behind.
fn rank_of(row: &UnclearRow, is_alone: bool, now: DateTime<Utc>) -> (u8, Option<DateTime<Utc>>) {
    let is_confirmed = row.is_confirmed();
    let is_trusted = is_confirmed || row.is_news_of_known();
    let is_weighty = row.is_weighty();
    if let Some(next) = row.due.filter(|due| *due > now)
        && (is_confirmed || row.is_pressing())
    {
        return (if is_trusted { 0 } else { 4 }, Some(next));
    }
    let is_guess = row.is_unusual() || row.is_noticed();
    let rank = if now - row.at > RECENT {
        if is_weighty { 8 } else { 9 }
    } else if is_trusted && is_weighty {
        1
    } else if is_trusted && row.is_unusual() {
        2
    } else if is_trusted && row.is_noticed() {
        3
    } else if is_confirmed && is_alone && row.says_something_new() {
        5
    } else if is_weighty {
        6
    } else if is_guess {
        LAST_URGENT
    } else {
        9
    };
    (rank, None)
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use letter_accounts::AccountId;
    use letter_attention::{MessageKey, Reason, ReasonValue, Rule};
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
            answered_at: None,
            text: None,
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
        let odd = |rule| entry(None, &[(rule, ReasonValue::Quote("0.1 GB".into()))]);
        let forger = [(Rule::Loss, SenderNotConfirmed)];
        let dated = entry(Some(1), &forger);
        let undated = entry(None, &forger);
        let doubted = [
            (Rule::NotUnderstood, SenderNotConfirmed),
            (
                Rule::SecondOpinion,
                ReasonValue::Quote("The roof is gone.".into()),
            ),
        ];
        let doubted = entry(None, &doubted);
        let greeting = entry(None, &[(Rule::Sender, FirstMail)]);

        let rank = |entry: &UnclearEntry| rank(entry, DateTime::UNIX_EPOCH);
        let ranks = [
            &registrar,
            &own_machine,
            &odd(Rule::OddFigure),
            &odd(Rule::SecondOpinion),
            &dated,
            &host,
            &undated,
            &doubted,
            &greeting,
        ]
        .map(rank);
        assert!(ranks.is_sorted(), "{ranks:?}");
        assert!(ranks.windows(2).all(|pair| pair[0] != pair[1]));
        assert_eq!(rank(&person), rank(&host));
    }
}
