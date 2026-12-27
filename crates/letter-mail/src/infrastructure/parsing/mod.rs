use chrono::{DateTime, Utc};
use mail_parser::{Headers, MessageParser, MessageRef};

use crate::domain::{
    address::Address,
    message::{Attachment, IncomingMessage},
};

const SPAM_HEADERS: &[&str] = &["X-Spam-Flag", "X-Spam-Status", "X-Spam"];
const SPAM_VERDICTS: &[&str] = &["yes", "true"];

/// Turns RFC 5322 bytes into a message. HTML bodies become plain text.
#[derive(Debug, Default, Clone, Copy)]
pub struct MimeParser;

impl MimeParser {
    /// Returns `None` when the bytes hold no headers at all.
    pub fn parse(self, raw: &[u8], received_at: DateTime<Utc>) -> Option<IncomingMessage> {
        let parsed = MessageParser::new().parse(raw)?;
        let from = Self::addresses(parsed.from())
            .into_iter()
            .next()
            .unwrap_or_else(|| Address::new("", "unknown"));
        let mut recipients = Self::addresses(parsed.to());
        recipients.extend(Self::addresses(parsed.cc()));
        let sent_at = parsed
            .date()
            .and_then(|date| DateTime::from_timestamp(date.to_timestamp(), 0))
            // A date from the future would pin the message to the top forever.
            .filter(|date| *date <= received_at + chrono::TimeDelta::days(1))
            .unwrap_or(received_at);
        let subject = parsed.subject().unwrap_or_default().trim().to_owned();
        let rfc_id = parsed.message_id().map_or_else(
            || format!("{}.{}@letter.invalid", sent_at.timestamp(), from.email),
            str::to_owned,
        );
        let list = |ids: Option<mail_parser::TextList<'_>>| -> Vec<String> {
            ids.map(|ids| ids.iter().map(str::to_owned).collect())
                .unwrap_or_default()
        };

        Some(IncomingMessage {
            in_reply_to: list(parsed.in_reply_to()).into_iter().next(),
            references: list(parsed.references()),
            is_mailing_list: parsed.headers().contains("List-Id"),
            flagged_as_spam: Self::is_flagged_as_spam(parsed.headers()),
            body: Self::body(parsed.root()),
            attachments: Self::attachments(parsed.root()),
            rfc_id,
            from,
            recipients,
            subject,
            sent_at,
        })
    }

    fn addresses(list: Option<mail_parser::AddressList<'_>>) -> Vec<Address> {
        list.map(|list| {
            list.mailboxes()
                .filter_map(|mailbox| {
                    let email = mailbox.address()?;
                    Some(Address::new(mailbox.name().unwrap_or_default(), email))
                })
                .collect()
        })
        .unwrap_or_default()
    }

    fn body(message: MessageRef<'_>) -> String {
        let text = message.text_bodies().collect::<Vec<_>>().join("\n\n");
        let mut lines: Vec<&str> = Vec::new();
        for line in text.lines().map(str::trim_end) {
            // Converted HTML tables leave long runs of blank lines.
            let repeats_blank = line.is_empty() && lines.last().is_none_or(|last| last.is_empty());
            if !repeats_blank {
                lines.push(line);
            }
        }
        lines.join("\n").trim_end().to_owned()
    }

    fn attachments(message: MessageRef<'_>) -> Vec<Attachment> {
        message
            .attachments()
            .filter_map(|part| {
                Some(Attachment {
                    name: part.attachment_name()?.to_owned(),
                    size: part.decoded_len() as u64,
                })
            })
            .collect()
    }

    fn is_flagged_as_spam(headers: Headers<'_>) -> bool {
        SPAM_HEADERS.iter().any(|name| {
            headers.get(*name).is_some_and(|header| {
                let value = String::from_utf8_lossy(header.raw_value()).to_lowercase();
                SPAM_VERDICTS
                    .iter()
                    .any(|verdict| value.trim_start().starts_with(verdict))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_a_russian_html_newsletter() {
        let raw = "From: =?UTF-8?B?0JDQvdC90LA=?= <Ann@Example.com>\r\n\
            To: bob@example.com\r\n\
            Subject: =?UTF-8?B?0J/RgNC40LLQtdGC?=\r\n\
            List-Id: <news.example.com>\r\n\
            X-Spam-Flag: YES\r\n\
            Content-Type: text/html; charset=utf-8\r\n\r\n\
            <style>p{color:red}</style><p>Первый</p><p>Второй</p>";

        let message = MimeParser
            .parse(raw.as_bytes(), Utc::now())
            .expect("a message");

        assert_eq!(message.from, Address::new("Анна", "ann@example.com"));
        assert_eq!(message.subject, "Привет");
        assert!(message.is_mailing_list && message.flagged_as_spam);
        assert!(message.body.contains("Первый") && message.body.contains("Второй"));
        assert!(!message.body.contains("color:red"));
    }
}
