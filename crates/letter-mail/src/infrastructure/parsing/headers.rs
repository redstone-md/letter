use chrono::{DateTime, Utc};
use letter_core::{Address, BulkMarks, MessageContent, MessageKey};
use mail_parser::{AddressList, Headers, MessageRef, TextList};

use super::received::trace_of;

const SPAM_HEADERS: &[&str] = &["X-Spam-Flag", "X-Spam-Status", "X-Spam"];
const SPAM_VERDICTS: &[&str] = &["yes", "true"];
/// Written by servers that deliver to another address than the one in To.
const DELIVERY_HEADERS: &[&str] = &["Delivered-To", "X-Original-To"];

/// Everything that stands in the headers. The rest keeps its default.
pub(super) fn headers_of(message: MessageRef<'_>) -> MessageContent {
    let headers = message.headers();
    let message_id = headers.message_id().map(str::to_owned);
    MessageContent {
        header_digest: match message_id {
            Some(_) => String::new(),
            None => MessageKey::digest(message.root_part().raw_headers()),
        },
        message_id,
        in_reply_to: ids(headers.in_reply_to()).into_iter().next(),
        references: ids(headers.references()),
        from: headers.all_from().flat_map(addresses).collect(),
        reply_to: headers.reply_to().map(addresses).unwrap_or_default(),
        to: headers.all_to().flat_map(addresses).collect(),
        cc: headers.all_cc().flat_map(addresses).collect(),
        delivered_to: DELIVERY_HEADERS
            .iter()
            .flat_map(|name| texts(headers, name))
            .map(|address| address.trim_matches(['<', '>']).to_lowercase())
            .collect(),
        subject: headers.subject().unwrap_or_default().trim().to_owned(),
        written_at: headers.date().and_then(date_of),
        trace: trace_of(headers),
        bulk: BulkMarks {
            list_id: text(headers, "List-Id"),
            unsubscribe: text(headers, "List-Unsubscribe"),
            is_one_click: text(headers, "List-Unsubscribe-Post")
                .is_some_and(|value| value.eq_ignore_ascii_case("List-Unsubscribe=One-Click")),
        },
        auto_submitted: text(headers, "Auto-Submitted").map(|value| value.to_lowercase()),
        precedence: text(headers, "Precedence").map(|value| value.to_lowercase()),
        flagged_as_spam: is_flagged_as_spam(headers),
        ..MessageContent::default()
    }
}

pub(super) fn date_of(date: mail_parser::DateTime) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(date.to_timestamp(), 0)
}

/// The first header of this name on one line.
pub(super) fn text(headers: Headers<'_>, name: &str) -> Option<String> {
    texts(headers, name).next()
}

fn texts<'m>(headers: Headers<'m>, name: &str) -> impl Iterator<Item = String> + use<'m> {
    let values: Vec<String> = headers
        .all(name)
        .map(|header| unfold(header.raw_value()))
        .collect();
    values.into_iter()
}

/// Joins a folded value into one line with single spaces.
pub(super) fn unfold(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ids(list: Option<TextList<'_>>) -> Vec<String> {
    list.map(|ids| ids.iter().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn addresses(list: AddressList<'_>) -> Vec<Address> {
    list.mailboxes()
        .filter_map(|mailbox| {
            let email = mailbox.address()?;
            Some(Address::new(mailbox.name().unwrap_or_default(), email))
        })
        .collect()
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
