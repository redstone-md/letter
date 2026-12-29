//! What stands first in Unclear.

use chrono::{DateTime, Utc};

use super::unclear::RECENT;
use crate::session::attention_state::{UnclearEntry, UnclearRow};

/// The last rank that Now shows beyond its first lines.
pub(super) const LAST_URGENT: u8 = 6;

/// First a confirmed sender, and the news of one that matters: dates ahead, the
/// nearest first, then what is urgent. Then the dates of others, the guesses
/// about confirmed mail, what a confirmed sender says for the first time, other
/// urgent mail of these days, what was urgent before, and the rest. Forgers
/// write of urgent things every day, so their mail stands behind. Among each
/// other the newest stay first.
pub(super) fn rank(entry: &UnclearEntry, now: DateTime<Utc>) -> (u8, Option<DateTime<Utc>>) {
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
    let guess = entry.rows.iter().filter_map(UnclearRow::guess).min();
    let rank = match (is_pressing, is_recent, guess) {
        (true, true, _) if is_trusted => 1,
        (false, true, Some(guess)) => 3 + guess,
        (false, true, None) if is_new && entry.group.is_none() => 5,
        (true, true, _) => LAST_URGENT,
        (true, false, _) => 7,
        _ => 8,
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
        let greeting = entry(None, &[(Rule::Sender, FirstMail)]);

        let rank = |entry: &UnclearEntry| rank(entry, DateTime::UNIX_EPOCH);
        let ranks = [
            &registrar,
            &own_machine,
            &dated,
            &odd(Rule::OddFigure),
            &odd(Rule::SecondOpinion),
            &host,
            &undated,
            &greeting,
        ]
        .map(rank);
        assert!(ranks.is_sorted(), "{ranks:?}");
        assert!(ranks.windows(2).all(|pair| pair[0] != pair[1]));
        assert_eq!(rank(&person), rank(&host));
    }
}
