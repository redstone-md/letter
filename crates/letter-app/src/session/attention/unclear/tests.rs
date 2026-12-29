use letter_accounts::AccountId;
use letter_attention::{MessageKey, Rule};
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

fn entry(due: Option<i64>, reasons: &[(Rule, ReasonValue)]) -> UnclearEntry {
    let now = DateTime::UNIX_EPOCH;
    let reasons = reasons.iter().map(|(rule, value)| Reason {
        rule: *rule,
        value: value.clone(),
        source: None,
    });
    let row = UnclearRow {
        due: due.map(|days| now + TimeDelta::days(days)),
        reasons: reasons.collect(),
        ..row(1, "text")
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
    let person = entry(None, &[(Rule::NotUnderstood, AsksQuestion)]);
    let forger = [(Rule::Loss, SenderNotConfirmed)];
    let dated = entry(Some(1), &forger);
    let undated = entry(None, &forger);
    let greeting = entry(None, &[(Rule::Sender, FirstMail)]);

    let rank = |entry: &UnclearEntry| rank(entry, DateTime::UNIX_EPOCH);
    let ranks = [&registrar, &dated, &host, &undated, &greeting].map(rank);
    assert!(ranks.is_sorted(), "{ranks:?}");
    assert!(ranks.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(rank(&person), rank(&host));
}
