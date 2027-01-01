use std::borrow::Cow;

use chrono::{DateTime, Utc};
use letter_core::{Address, BulkMarks, MessageContent, MessageKey};
use mail_parser::{AddressList, Charset, Headers, MessageParser, MessageRef, TextList};

use super::{
    charset::{declared_in, decode},
    reading::{MAX_LINE, Reading},
    received::trace_of,
    tidy::one_line,
    words,
};

const SPAM_HEADERS: &[&str] = &["X-Spam-Flag", "X-Spam-Status", "X-Spam"];
const SPAM_VERDICTS: &[&str] = &["yes", "true"];
/// Written by servers that deliver to another address than the one in To.
const DELIVERY_HEADERS: &[&str] = &["Delivered-To", "X-Original-To"];

const MAX_SUBJECT: usize = 4096;
const MAX_PEOPLE: usize = 2000;
const MAX_DELIVERIES: usize = 50;
/// Of a longer thread, the first and the newest messages are kept.
const MAX_REFERENCES: usize = 200;
/// RFC 5322 allows no longer line.
const MAX_ID: usize = 998;

/// So many lines or encoded words get an alphabet of their own. No honest mail
/// has more, and each one takes time.
pub(super) const MAX_JUDGED: usize = 2000;

/// Everything that stands in the headers. The rest keeps its default.
pub(super) fn headers_of(message: MessageRef<'_>, reading: &mut Reading) -> MessageContent {
    let root = message.root_part();
    let block = match in_utf8(root.raw_headers(), declared_in(&root)) {
        Cow::Borrowed(block) => words::repaired(block),
        Cow::Owned(block) => Cow::Owned(words::repaired(&block).into_owned()),
    };
    let content = match block {
        // Some senders write other alphabets into headers without marking them.
        Cow::Owned(block) => MessageParser::new()
            .parse_headers(&block)
            .map(|message| read(message.headers(), reading)),
        Cow::Borrowed(_) => None,
    };
    let content = content.unwrap_or_else(|| read(message.headers(), reading));
    MessageContent {
        header_digest: match content.message_id {
            Some(_) => String::new(),
            None => digest(message),
        },
        ..content
    }
}

fn read(headers: Headers<'_>, reading: &mut Reading) -> MessageContent {
    let subject = one_line(headers.subject().unwrap_or_default());
    MessageContent {
        message_id: headers.message_id().and_then(id),
        in_reply_to: ids(headers.in_reply_to()).next(),
        references: references(headers),
        from: senders(headers),
        reply_to: people(headers.reply_to(), reading),
        to: people(headers.all_to(), reading),
        cc: people(headers.all_cc(), reading),
        delivered_to: DELIVERY_HEADERS
            .iter()
            .flat_map(|name| texts(headers, name))
            .map(|address| address.trim_matches(['<', '>']).to_lowercase())
            .take(MAX_DELIVERIES)
            .collect(),
        subject: reading.cut(subject, MAX_SUBJECT),
        written_at: headers.date().and_then(date_of),
        trace: trace_of(headers, reading),
        bulk: BulkMarks {
            list_id: text(headers, "List-Id"),
            unsubscribe: text(headers, "List-Unsubscribe"),
            is_one_click: text(headers, "List-Unsubscribe-Post")
                .is_some_and(|value| value.eq_ignore_ascii_case("List-Unsubscribe=One-Click")),
        },
        auto_submitted: keyword(headers, "Auto-Submitted"),
        precedence: keyword(headers, "Precedence"),
        flagged_as_spam: is_flagged_as_spam(headers),
        ..MessageContent::default()
    }
}

/// The header block in UTF-8, borrowed when it already is.
pub(super) fn in_utf8(block: &[u8], declared: Option<Charset>) -> Cow<'_, [u8]> {
    if std::str::from_utf8(block).is_ok() {
        return Cow::Borrowed(block);
    }
    // Servers add lines of their own, so each line has its own character set.
    let declared = declared.filter(|charset| *charset != Charset::Utf8);
    let mut lines = block.split_inclusive(|byte| *byte == b'\n');
    let mut judged = 0;
    let mut text = Vec::with_capacity(block.len() * 2);
    while judged < MAX_JUDGED
        && let Some(line) = lines.next()
    {
        judged += usize::from(!line.is_ascii());
        text.extend_from_slice(decode(line, declared).as_bytes());
    }
    let rest = lines.collect::<Vec<_>>().concat();
    text.extend_from_slice(decode(&rest, declared).as_bytes());
    Cow::Owned(text)
}

/// Names a message without an id. The `Content-` lines are left out: they are
/// missing while only an excerpt of the message is here.
fn digest(message: MessageRef<'_>) -> String {
    let headers = message.headers();
    if headers.is_empty() {
        return MessageKey::digest(message.raw());
    }
    let mut lines = Vec::new();
    for header in headers.iter() {
        let name = header.raw_name().to_ascii_lowercase();
        if !name.starts_with("content-") {
            lines.extend_from_slice(name.as_bytes());
            lines.push(b':');
            lines.extend_from_slice(header.raw_value().trim_ascii());
            lines.push(b'\n');
        }
    }
    MessageKey::digest(&lines)
}

/// `None` for a date that does not exist.
pub(super) fn date_of(date: mail_parser::DateTime) -> Option<DateTime<Utc>> {
    // Leap seconds are written as 60.
    let second = date.second.min(59);
    let date = mail_parser::DateTime { second, ..date };
    let is_day =
        chrono::NaiveDate::from_ymd_opt(date.year.into(), date.month.into(), date.day.into())
            .is_some();
    (date.is_valid() && is_day)
        .then(|| DateTime::from_timestamp(date.to_timestamp(), 0))
        .flatten()
}

/// The first header of this name on one line.
pub(super) fn text(headers: Headers<'_>, name: &str) -> Option<String> {
    texts(headers, name).next()
}

fn texts<'m>(headers: Headers<'m>, name: &str) -> impl Iterator<Item = String> + use<'m> {
    let values: Vec<String> = headers
        .all(name)
        .take(MAX_DELIVERIES)
        .map(|header| unfold(header.raw_value()))
        .collect();
    values.into_iter()
}

/// The first word, without the parameters and comments that may follow it.
fn keyword(headers: Headers<'_>, name: &str) -> Option<String> {
    let value = text(headers, name)?.to_lowercase();
    let word = value.split([';', '(', ' ']).next()?;
    (!word.is_empty()).then(|| word.to_owned())
}

/// Joins a folded value into one line with single spaces. A longer line than
/// any server writes loses its end.
pub(super) fn unfold(raw: &[u8]) -> String {
    let raw = &raw[..raw.len().min(MAX_LINE)];
    let text = String::from_utf8_lossy(raw);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn id(given: &str) -> Option<String> {
    let given = given.trim();
    (!given.is_empty() && given.len() <= MAX_ID).then(|| given.to_owned())
}

pub(super) fn ids(list: Option<TextList<'_>>) -> impl Iterator<Item = String> {
    list.into_iter().flat_map(|list| list.iter()).filter_map(id)
}

fn references(headers: Headers<'_>) -> Vec<String> {
    let mut references: Vec<String> = ids(headers.references()).collect();
    if references.len() > MAX_REFERENCES {
        references.drain(1..=references.len() - MAX_REFERENCES);
    }
    references
}

/// Two different senders are a warning, the same one twice is not.
fn senders(headers: Headers<'_>) -> Vec<Address> {
    let mut senders: Vec<Address> = Vec::new();
    for sender in headers.all_from().flat_map(addresses) {
        if senders.len() < MAX_DELIVERIES && !senders.iter().any(|known| known.is(&sender.email)) {
            senders.push(sender);
        }
    }
    senders
}

fn people<'m>(
    lists: impl IntoIterator<Item = AddressList<'m>>,
    reading: &mut Reading,
) -> Vec<Address> {
    reading.take(lists.into_iter().flat_map(addresses), MAX_PEOPLE)
}

/// Nobody receives them, so only drafts name them.
pub(super) struct BlindCopies {
    pub people: Vec<Address>,
    /// There are more than Letter reads.
    pub is_cut: bool,
}

pub(super) fn blind_copies(raw: &[u8]) -> BlindCopies {
    let parsed = MessageParser::new().parse_headers(raw.trim_ascii_start());
    let mut reading = Reading::default();
    let people = parsed.map_or_else(Vec::new, |message| {
        people(message.headers().all_bcc(), &mut reading)
    });
    BlindCopies {
        people,
        is_cut: !reading.into_gaps().is_empty(),
    }
}

/// Whether a draft names somebody without an address yet.
pub(super) fn has_unfinished_people(raw: &[u8]) -> bool {
    let parsed = MessageParser::new().parse_headers(raw.trim_ascii_start());
    parsed.is_some_and(|message| {
        let headers = message.headers();
        headers
            .all_to()
            .chain(headers.all_cc())
            .chain(headers.all_bcc())
            .flat_map(|list| list.mailboxes())
            .any(|mailbox| !mailbox.address().unwrap_or_default().contains('@'))
    })
}

fn addresses(list: AddressList<'_>) -> impl Iterator<Item = Address> {
    list.mailboxes().filter_map(|mailbox| {
        let email = mailbox.address()?;
        let name = one_line(mailbox.name().unwrap_or_default());
        Some(Address::new(name, email))
    })
}

fn is_flagged_as_spam(headers: Headers<'_>) -> bool {
    SPAM_HEADERS.iter().any(|name| {
        text(headers, name).is_some_and(|value| {
            let value = value.to_lowercase();
            SPAM_VERDICTS
                .iter()
                .any(|verdict| value.starts_with(verdict))
        })
    })
}
