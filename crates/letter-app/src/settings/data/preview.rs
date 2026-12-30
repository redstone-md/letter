//! The lines that say what an import would change.

use letter_accounts::{Account, Endpoint};
use letter_work::{AddedWork, ImportPreview, QueuedLetter};
use rust_i18n::t;

use super::access::access_words;
use crate::shared::{dates::DateLabel, plural::grouped};

/// One line. A file may name thousands of things, so only those in sight are
/// drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Head(String),
    Fact(String),
    /// Something with details below it.
    Entry(String, Vec<String>),
    /// What only comes with a tick.
    Access(String),
}

/// From what changes to what stays.
pub fn lines(preview: &ImportPreview) -> Vec<Line> {
    let title = |key: &str| t!(format!("data.sheet.{key}")).into_owned();
    let mut lines = Vec::new();
    if preview.changes_settings && !brings_more_than_settings(preview) {
        lines.push(Line::Fact(title("only_settings")));
    }
    let mut section = |head: String, entries: Vec<Line>| {
        if !entries.is_empty() {
            lines.push(Line::Head(head));
            lines.extend(entries);
        }
    };
    section(title("added"), added(preview));
    let queued = preview.work.queued.iter().map(letter);
    section(title("queued"), queued.collect());
    let accounts = preview.new_accounts.iter().map(account);
    section(title("new_accounts"), accounts.collect());
    let access = preview.access.iter().map(access_words).map(Line::Access);
    section(title("access_head"), access.collect());
    let known = preview.known_accounts.iter().map(ToString::to_string);
    section(title("known_accounts"), known.map(Line::Fact).collect());
    for (key, names) in [
        ("lost_files", &preview.lost_files),
        ("kept_themes", &preview.kept_themes),
        ("kept_replies", &preview.kept_replies),
    ] {
        section(title(key), names.iter().cloned().map(Line::Fact).collect());
    }
    lines
}

/// Whether the file has something that is not here. What would stay as it is
/// does not count.
pub fn brings_anything(preview: &ImportPreview) -> bool {
    preview.changes_settings || brings_more_than_settings(preview)
}

fn brings_more_than_settings(preview: &ImportPreview) -> bool {
    !added(preview).is_empty() || !preview.new_accounts.is_empty() || !preview.access.is_empty()
}

fn added(preview: &ImportPreview) -> Vec<Line> {
    let work = &preview.work;
    let mut facts = counts(work);
    let names = [
        ("replies", &preview.new_replies),
        ("themes", &preview.new_themes),
    ];
    for (key, names) in names.into_iter().filter(|(_, names)| !names.is_empty()) {
        let text = t!(format!("data.sheet.{key}"), names = names.join(", "));
        facts.push(text.into_owned());
    }
    if preview.brings_spam_filter {
        facts.push(t!("data.sheet.spam_filter").into_owned());
    }
    facts.into_iter().map(Line::Fact).collect()
}

fn counts(work: &AddedWork) -> Vec<String> {
    let counts = [
        ("cases", work.cases),
        ("continued_cases", work.continued_cases),
        ("decisions", work.decisions),
        ("drafts", work.drafts),
        ("sent", work.sent),
        ("kept", work.kept),
        ("mails", work.mails),
        ("addresses", work.addresses),
        ("organisations", work.organisations),
        ("views", work.views),
        ("newsletters", work.newsletters),
        ("rest", work.rest),
    ];
    let counts = counts.into_iter().filter(|(_, count)| *count > 0);
    let words = |(key, count)| {
        let count = grouped(count as u64);
        t!(format!("data.sheet.{key}"), count = count).into_owned()
    };
    counts.map(words).collect()
}

fn letter(letter: &QueuedLetter) -> Line {
    let subject = match letter.subject.trim() {
        "" => t!("mail.no_subject").into_owned(),
        subject => subject.to_owned(),
    };
    let to: Vec<_> = letter
        .recipients
        .iter()
        .map(|to| to.email.as_str())
        .collect();
    let title = t!(
        "data.sheet.queued_to",
        subject = subject,
        to = to.join(", ")
    );
    let plan = letter.plan.as_ref().map(|plan| {
        let time = DateLabel::new(plan.chosen().to_utc()).full();
        t!("data.sheet.plan", time = time).into_owned()
    });
    let doubt = letter
        .may_be_out
        .then(|| t!("data.sheet.may_be_out").into_owned());
    Line::Entry(title.into_owned(), plan.into_iter().chain(doubt).collect())
}

/// A file from somebody else could name servers of its own.
fn account(account: &Account) -> Line {
    let server = |it: &Endpoint| format!("{}:{}", it.host, it.port);
    let servers = t!(
        "data.sheet.servers",
        imap = server(&account.imap),
        smtp = server(&account.smtp)
    );
    let mut details = vec![servers.into_owned()];
    let own = account.addresses.iter().map(|own| own.pattern.to_string());
    let own: Vec<_> = own.collect();
    for (key, addresses) in [("own_addresses", &own), ("forwarders", &account.forwarders)] {
        if !addresses.is_empty() {
            let addresses = addresses.join(", ");
            let text = t!(format!("data.sheet.{key}"), addresses = addresses);
            details.push(text.into_owned());
        }
    }
    Line::Entry(account.address.clone(), details)
}
