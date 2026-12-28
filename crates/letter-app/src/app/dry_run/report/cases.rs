//! The cases that Letter would raise.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{Party, Reason};
use rust_i18n::t;

use super::{
    super::findings::{Findings, reason_key},
    Detail,
    html::{escape, folded, foreign, head, number_head, section, table},
};
use crate::{
    session::attention_state::{CaseRow, DueTime},
    shared::{dates::DateLabel, due::Urgency, plural::plural},
};

/// A case that nobody wrote about for so long stands apart from the rest.
const RECENT: TimeDelta = TimeDelta::days(60);
/// Reasons that are told of one mail.
const REASONS: usize = 3;

pub fn section_of(findings: &Findings, detail: Detail) -> String {
    let now = findings.at;
    let (recent, older): (Vec<_>, Vec<_>) =
        findings.cases.iter().partition(|case| is_recent(case, now));
    let mut body = if recent.is_empty() {
        format!("<p>{}</p>", escape(&t!("dry_run.cases.none")))
    } else {
        rows(&recent, now, detail)
    };
    if !older.is_empty() {
        let title = plural("dry_run.cases.older", older.len() as u64);
        body.push_str(&folded(&title, &rows(&older, now, detail)));
    }
    if findings.closed_by_them > 0 {
        let closed = plural("dry_run.cases.closed", findings.closed_by_them as u64);
        body.push_str(&format!("<p class=\"muted\">{}</p>", escape(&closed)));
    }
    let hint = t!("dry_run.cases.hint");
    section(&t!("dry_run.cases.title"), &hint, &body)
}

fn is_recent(case: &CaseRow, now: DateTime<Utc>) -> bool {
    matches!(case.due, DueTime::At { .. }) || now - case.last_news_at <= RECENT
}

fn rows(cases: &[&CaseRow], now: DateTime<Utc>, detail: Detail) -> String {
    let heads = [
        head(&t!("dry_run.cases.due")),
        head(&t!("dry_run.cases.who")),
        head(&t!("dry_run.cases.why")),
        head(&t!("dry_run.cases.mailbox")),
        head(&t!("dry_run.cases.since")),
        number_head(&t!("dry_run.cases.mails")),
    ];
    let rows: String = cases.iter().map(|case| row(case, now, detail)).collect();
    table(&heads, &rows)
}

fn row(case: &CaseRow, now: DateTime<Utc>, detail: Detail) -> String {
    let due = case.time_left(now);
    let shape = match due.urgency() {
        Urgency::Undated => "undated",
        Urgency::Passed => "passed",
        _ => "ahead",
    };
    let party = match &case.party {
        Party::Organisation(id) => id.as_str(),
        Party::Person(address) => address,
    };
    let text = match detail {
        Detail::Names => String::new(),
        Detail::Text => text_of(case),
    };
    format!(
        "<tr><td><span class=\"due {shape}\">{due}</span></td>\
         <td>{who}<br><small>{party}</small></td><td>{why}{text}</td>\
         <td>{mailbox}</td><td class=\"when\">{since}</td><td class=\"number\">{mails}</td></tr>",
        due = escape(&due.words()),
        who = foreign(&case.who),
        party = foreign(party),
        why = escape(&reason_words(&case.reasons)),
        mailbox = foreign(case.account.as_str()),
        since = escape(&DateLabel::new(case.opened_at).short()),
        mails = case.keys.len(),
    )
}

/// The subject, and the sentences that say what is lost and until when.
fn text_of(case: &CaseRow) -> String {
    let mut quotes: Vec<&str> = [&case.consequence, &case.due_quote]
        .into_iter()
        .flatten()
        .map(|quote| quote.text.as_str())
        .collect();
    quotes.dedup();
    let quotes: String = quotes
        .iter()
        .map(|quote| format!("<q>{}</q>", foreign(quote)))
        .collect();
    format!(
        "<div class=\"text\"><b>{}</b>{quotes}</div>",
        foreign(&case.title)
    )
}

/// The strongest reasons in words that repeat nothing of the mail.
pub fn reason_words(reasons: &[Reason]) -> String {
    let mut words: Vec<String> = Vec::new();
    for reason in reasons {
        let word = t!(format!("dry_run.reason.{}", reason_key(reason))).into_owned();
        if words.len() < REASONS && !words.contains(&word) {
            words.push(word);
        }
    }
    words.join(" · ")
}
