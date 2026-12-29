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
