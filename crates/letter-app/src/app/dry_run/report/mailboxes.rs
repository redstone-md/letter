//! Mailboxes: not read and why, how far, and who checks their senders.

use letter_mail::AccountState;
use rust_i18n::t;

use super::{
    super::findings::{MailboxFinding, Reach, ServerNames},
    html::{escape, foreign, head, number_head, section, table},
};
use crate::{
    accounts::failure_words,
    session::Mailbox,
    shared::{
        dates::DateLabel,
        phrase::list,
        plural::{grouped, plural},
    },
};

/// Names of one server that are told; forgers can write any number.
const NAMES: usize = 5;

/// Stands high in the report: mail of these mailboxes is missing everywhere.
pub fn not_read(mailboxes: &[MailboxFinding]) -> String {
    let lines: String = mailboxes
        .iter()
        .filter(|finding| finding.reach == Reach::NotRead)
        .map(|finding| {
            let address = foreign(&finding.account.address);
            let why = escape(&why_not(finding.mailbox.as_ref()));
            format!("<li><b>{address}</b>: {why}</li>")
        })
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    let lines = format!("<ul class=\"lost\">{lines}</ul>");
    let hint = t!("dry_run.not_read.hint");
    section(&t!("dry_run.not_read.title"), &hint, &lines)
}

fn why_not(mailbox: Option<&Mailbox>) -> String {
    let words = mailbox.map(failure_words).unwrap_or_default();
    if words.is_empty() {
        t!("dry_run.not_read.no_answer").into_owned()
    } else {
        words.join(", ")
    }
}

pub fn all(mailboxes: &[MailboxFinding]) -> String {
    let rows: String = mailboxes.iter().map(row).collect();
    let heads = [
        head(&t!("dry_run.mailbox.address")),
        head(&t!("dry_run.mailbox.read")),
        number_head(&t!("place.needs_me_short")),
        number_head(&t!("place.unclear")),
        head(&t!("dry_run.mailbox.oldest")),
        head(&t!("dry_run.mailbox.servers")),
    ];
    let hint = t!("dry_run.mailbox.hint");
    section(&t!("dry_run.mailbox.title"), &hint, &table(&heads, &rows))
}

fn row(finding: &MailboxFinding) -> String {
    let count = |number| format!("<td class=\"number\">{}</td>", grouped(number));
    let oldest = finding.oldest.map(|date| DateLabel::new(date).short());
    format!(
        "<tr><th scope=\"row\">{address}</th><td>{read}</td>{cases}{unclear}\
         <td class=\"when\">{oldest}</td><td>{servers}</td></tr>",
        address = foreign(&finding.account.address),
        read = escape(&read_words(finding)),
        cases = count(finding.needs_me),
        unclear = count(finding.unclear),
        oldest = escape(&oldest.unwrap_or_default()),
        servers = escape(&server_words(&finding.names)),
    )
}

/// How much is here, and what keeps the rest away.
fn read_words(finding: &MailboxFinding) -> String {
    if finding.reach == Reach::NotRead {
        return why_not(finding.mailbox.as_ref());
    }
    let mut words = vec![if finding.local < finding.remote {
        t!(
            "health.part",
            here = grouped(finding.local),
            total = grouped(finding.remote)
        )
        .into_owned()
    } else {
        plural("health.messages", finding.local)
    }];
    let Some(mailbox) = &finding.mailbox else {
        return words.concat();
    };
    if let AccountState::NotRead { .. } | AccountState::Waiting { .. } = mailbox.state {
        words.extend(failure_words(mailbox));
    }
    if mailbox.paused_until.is_some() {
        words.push(t!("dry_run.mailbox.paused").into_owned());
    }
    for folder in mailbox.refused_folders() {
        words.push(t!("health.folder_refused", folder = folder).into_owned());
    }
    words.join(" · ")
}

fn server_words(names: &ServerNames) -> String {
    let seen = names.seen.iter().take(NAMES);
    let seen: Vec<_> = seen
        .map(|(name, count)| format!("{name} ({count})"))
        .collect();
    let verdict = if !names.learnt.is_empty() {
        t!("dry_run.server.trusted", names = list(&names.learnt))
    } else if names.writes_none {
        t!("dry_run.server.none")
    } else {
        t!("dry_run.server.unknown", count = names.asked)
    };
    if seen.is_empty() {
        return verdict.into_owned();
    }
    format!(
        "{verdict}; {}",
        t!("dry_run.server.seen", names = seen.join(", "))
    )
}
