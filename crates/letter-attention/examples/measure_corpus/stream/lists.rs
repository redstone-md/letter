//! Causes, senders, patterns and words as tables with examples.

use std::fmt::Write;

use letter_attention::UnclearGroup;

use super::{
    board::RowKey,
    play::Entry,
    ranking::{self, Found},
};

const EXAMPLES: usize = 3;
const MOST_LINES: usize = 40;
const MOST_WORDS: usize = 140;

pub fn ranks(text: &mut String, title: &str, mails: &[Found<'_>]) {
    let _ = write!(
        text,
        "## {title}: {} mails, {} rows with new mail\n\n\
         | cause | mails | half A | half B | rows | alone | free with all above | by stream |\n\
         |---|---:|---:|---:|---:|---:|---:|---|\n",
        mails.len(),
        ranking::rows(mails),
    );
    let ranks = ranking::causes(mails);
    for rank in ranks.iter().take(MOST_LINES) {
        let shown = rank.mails.iter().filter(|(_, it)| it.may_be_shown).count();
        let streams = ranking::groups(&rank.mails, |(stream, _)| (*stream).to_owned());
        let streams = streams
            .iter()
            .map(|(name, of)| format!("{name} {}", of.len()));
        let _ = writeln!(
            text,
            "| {} | {} | {shown} | {} | {} | {} | {} | {} |",
            rank.name,
            rank.mails.len(),
            rank.mails.len() - shown,
            rank.rows,
            rank.sole,
            rank.freed,
            streams.collect::<Vec<_>>().join(", "),
        );
    }
    text.push('\n');
    for rank in ranks.iter().take(MOST_LINES) {
        let _ = writeln!(text, "- **{}**", rank.name);
        for (_, entry) in ranking::examples(&rank.mails, EXAMPLES) {
            let _ = writeln!(text, "  - {}", example(entry, Some(&rank.name)));
        }
    }
    text.push('\n');
}

pub fn example(entry: &Entry, cause: Option<&str>) -> String {
    let sample = &entry.sample;
    let mut line = format!(
        "`{}` {}: \"{}\" ({})",
        sample.id, sample.from, sample.subject, sample.why
    );
    let mut causes = entry.causes.iter();
    let words = causes.find(|known| Some(known.name.as_str()) == cause);
    if let Some(words) = words.and_then(|cause| cause.words.as_ref()) {
        let _ = write!(line, " -> \"{}\"", short(words));
    }
    line
}

fn short(words: &str) -> String {
    let words = words.replace('|', "/");
    if words.chars().count() <= MOST_WORDS {
        return words;
    }
    let start: String = words.chars().take(MOST_WORDS).collect();
    start + "..."
}

pub fn row_name(entry: &Entry) -> &'static str {
    match &entry.row {
        Some(RowKey::Mail(_)) => "alone",
        Some(RowKey::Group(group)) => match group {
            UnclearGroup::Text(_) => "one row for each text",
            UnclearGroup::FirstSeen(_) => "one row for each organisation (short history)",
            UnclearGroup::UnconfirmedUrgent => "unconfirmed and urgent",
            UnclearGroup::UrgentBulk => "bulk mail with urgent words",
            UnclearGroup::BulkMail => "other bulk mail",
            UnclearGroup::NewPeople => "new people",
            UnclearGroup::NewServices => "new services",
            UnclearGroup::Unnoticed => "known senders, nothing noticed",
            UnclearGroup::Doubted => "known senders, weakly doubted",
        },
        None => "none",
    }
}

pub fn groups<'a>(
    text: &mut String,
    title: &str,
    mails: &[Found<'a>],
    key: impl Fn(&Found<'a>) -> String,
) {
    let _ = write!(
        text,
        "## {title}\n\n| kind | mails | different rows | rows with new mail |\n|---|---:|---:|---:|\n"
    );
    for (name, mails) in ranking::groups(mails, key) {
        let _ = writeln!(
            text,
            "| {name} | {} | {} | {} |",
            mails.len(),
            ranking::different_rows(&mails),
            ranking::rows(&mails),
        );
    }
    text.push('\n');
}

pub fn senders(text: &mut String, mails: &[Found<'_>]) {
    let shown: Vec<_> = mails
        .iter()
        .filter(|(_, it)| it.may_be_shown)
        .copied()
        .collect();
    let _ = write!(
        text,
        "## Senders of the most noise in sight (half A)\n\n\
         | sender | mails | different rows | rows with new mail | most frequent cause |\n\
         |---|---:|---:|---:|---|\n"
    );
    let by_domain = ranking::groups(&shown, |(stream, entry)| {
        format!("{stream}: {}", entry.sample.domain())
    });
    lines(text, &by_domain);
}

pub fn patterns(text: &mut String, mails: &[Found<'_>]) {
    let shown: Vec<_> = mails
        .iter()
        .filter(|(_, it)| it.may_be_shown)
        .copied()
        .collect();
    let _ = write!(
        text,
        "## Patterns of the most noise in sight (half A)\n\nMany different rows for one pattern \
         mean that the masks do not see one text in its mails.\n\n\
         | pattern | mails | different rows | rows with new mail | most frequent cause |\n\
         |---|---:|---:|---:|---|\n"
    );
    let by_pattern = ranking::groups(&shown, |(stream, entry)| {
        format!("{stream}: {}", entry.template)
    });
    lines(text, &by_pattern);
}

fn lines(text: &mut String, groups: &[(String, Vec<Found<'_>>)]) {
    for (name, mails) in groups.iter().take(MOST_LINES) {
        let causes = ranking::causes(mails);
        let _ = writeln!(
            text,
            "| {name} | {} | {} | {} | {} |",
            mails.len(),
            ranking::different_rows(mails),
            ranking::rows(mails),
            causes.first().map_or("", |rank| rank.name.as_str()),
        );
    }
    text.push('\n');
}

pub fn words(text: &mut String, mails: &[Found<'_>]) {
    let shown: Vec<_> = mails
        .iter()
        .filter(|(_, it)| it.may_be_shown)
        .copied()
        .collect();
    text.push_str(
        "## Words that hold noise back (half A)\n\n| cause | words | mails | patterns | one of \
         them |\n|---|---|---:|---:|---|\n",
    );
    for phrase in ranking::phrases(&shown).iter().take(3 * MOST_LINES) {
        let patterns = ranking::groups(&phrase.mails, |(_, entry)| entry.template.clone());
        let _ = writeln!(
            text,
            "| {} | {} | {} | {} | `{}` |",
            phrase.cause,
            short(&phrase.words),
            phrase.mails.len(),
            patterns.len(),
            phrase.mails[0].1.sample.id,
        );
    }
    text.push('\n');
}
