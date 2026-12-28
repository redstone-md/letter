mod alternatives;
mod calendar;
mod headers;
mod names;
mod protected;
mod received;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{Alternative, AlternativeKind, Arrival, Attachment, Gap, MessageContent};
use mail_parser::{MessageParser, MessagePart, MessageRef, decoders::html::html_to_text};

use self::{
    headers::{date_of, headers_of},
    names::file_name,
};
use crate::domain::message::{AttachedFile, HtmlBody, IncomingMessage, InlineImage, ReadStage};

/// Turns RFC 5322 bytes into a message. HTML bodies become plain text.
#[derive(Debug, Default, Clone, Copy)]
pub struct MimeParser;

impl MimeParser {
    /// Reads `raw`, which holds as much of the message as `stage` says.
    /// Returns `None` when the bytes hold no headers at all.
    ///
    /// `internal_date` is what the server says about the arrival. It stays
    /// `None` when the server says nothing.
    pub fn parse(
        self,
        raw: &[u8],
        internal_date: Option<DateTime<Utc>>,
        stage: ReadStage,
    ) -> Option<IncomingMessage> {
        let parsed = MessageParser::new().parse(raw)?;
        let root = parsed.root();
        let mut content = headers_of(root);
        let received = parsed.all_received().next().and_then(|hop| hop.date());
        let arrival = Arrival::decide(received.and_then(date_of), internal_date);
        let sent_at = Self::list_date(&content, arrival);
        let rfc_id = content.message_id.clone().unwrap_or_else(|| {
            let sender = content.sender().email;
            format!("{}.{sender}@letter.invalid", sent_at.timestamp())
        });

        let html = Self::html(root);
        let mut body = String::new();
        if stage == ReadStage::Headers {
            content.gaps.push(Gap::TextMissing);
        } else {
            body = Self::body(root);
            content.attachments = Self::attachments(root, html.as_ref());
            content.alternatives = Self::alternatives(root, html.as_ref(), stage);
        }
        match stage {
            ReadStage::Excerpt => content.gaps.push(Gap::MiddleMissing),
            ReadStage::Cut => content.gaps.push(Gap::Cut),
            ReadStage::Headers | ReadStage::Complete => {}
        }
        Some(IncomingMessage {
            rfc_id,
            sent_at,
            arrival,
            body,
            html,
            content,
        })
    }

    /// A date from the future would pin the message to the top forever.
    fn list_date(content: &MessageContent, arrival: Arrival) -> DateTime<Utc> {
        let latest = arrival.at.unwrap_or_else(Utc::now);
        content
            .written_at
            .filter(|date| *date <= latest + TimeDelta::days(1))
            .unwrap_or(latest)
    }

    /// Every version that a mail program may show.
    fn alternatives(
        message: MessageRef<'_>,
        html: Option<&HtmlBody>,
        stage: ReadStage,
    ) -> Vec<Alternative> {
        let plain = message
            .text_body()
            .filter(|part| !part.is_content_type("text", "html"))
            .filter_map(|part| part.text())
            .collect::<Vec<_>>()
            .join("\n\n");
        let plain = (!plain.trim().is_empty())
            .then(|| Alternative::whole(AlternativeKind::Plain, tidy(&plain)));
        let designed = html.map(|html| {
            Alternative::whole(AlternativeKind::Html, tidy(&html_to_text(&html.markup)))
        });
        plain
            .into_iter()
            .chain(designed)
            .map(|part| Alternative {
                is_complete: stage == ReadStage::Complete,
                ..part
            })
            .collect()
    }

    fn body(message: MessageRef<'_>) -> String {
        let text = message.text_bodies().collect::<Vec<_>>().join("\n\n");
        tidy(&text)
    }

    /// `None` for plain text messages. Several HTML parts follow one another.
    fn html(message: MessageRef<'_>) -> Option<HtmlBody> {
        let markup = message
            .html_body()
            .filter(|part| part.is_content_type("text", "html"))
            .filter_map(|part| part.text().map(|text| text.into_owned()))
            .collect::<Vec<_>>()
            .join("\n");
        if markup.trim().is_empty() {
            return None;
        }
        let images = message
            .parts()
            .filter_map(|part| {
                let content_id = part.content_id()?;
                let is_used =
                    markup.contains(content_id) || markup.contains(&content_id.replace('@', "%40"));
                is_used.then(|| InlineImage {
                    content_id: content_id.to_owned(),
                    data: part.decoded().into_owned(),
                })
            })
            .collect();
        Some(HtmlBody { markup, images })
    }

    /// The attached file at a position in `Message::attachments`.
    pub fn attached_file(self, raw: &[u8], index: usize) -> Option<AttachedFile> {
        let parsed = MessageParser::new().parse(raw)?;
        let html = Self::html(parsed.root());
        let part = Self::attached_parts(parsed.root(), html.as_ref()).nth(index)?;
        Some(AttachedFile {
            name: file_name(&part, index),
            data: part.decoded().into_owned(),
        })
    }

    fn attachments(message: MessageRef<'_>, html: Option<&HtmlBody>) -> Vec<Attachment> {
        Self::attached_parts(message, html)
            .enumerate()
            .map(|(index, part)| Attachment {
                name: file_name(&part, index),
                size: part.decoded_len() as u64,
                media_type: media_type(&part),
            })
            .collect()
    }

    /// Pictures shown in the text are not attachments.
    fn attached_parts<'m>(
        message: MessageRef<'m>,
        html: Option<&HtmlBody>,
    ) -> impl Iterator<Item = MessagePart<'m>> {
        message.attachments().filter(move |part| {
            let is_shown = part.content_id().is_some_and(|id| {
                html.is_some_and(|html| html.images.iter().any(|image| image.content_id == id))
            });
            !is_shown
        })
    }
}

fn media_type(part: &MessagePart<'_>) -> String {
    part.content_type()
        .and_then(|kind| Some(format!("{}/{}", kind.ctype(), kind.subtype()?).to_lowercase()))
        .unwrap_or_default()
}

/// Text as it is stored: without trailing spaces and runs of blank lines, which
/// converted HTML tables leave behind.
fn tidy(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        let repeats_blank = line.is_empty() && lines.last().is_none_or(|last| last.is_empty());
        if !repeats_blank {
            lines.push(line);
        }
    }
    lines.join("\n").trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use letter_core::Address;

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
            .parse(raw.as_bytes(), None, ReadStage::Complete)
            .expect("a message");

        let content = &message.content;
        assert_eq!(content.sender(), Address::new("Анна", "ann@example.com"));
        assert_eq!(content.subject, "Привет");
        assert!(content.is_bulk() && content.flagged_as_spam);
        assert!(message.body.contains("Первый") && message.body.contains("Второй"));
        assert!(!message.body.contains("color:red"));
        assert!(
            message
                .html
                .is_some_and(|html| html.markup.contains("color:red"))
        );
    }

    #[test]
    fn a_picture_in_the_text_is_not_an_attachment() {
        let raw = "From: ann@example.com\r\n\
            Content-Type: multipart/related; boundary=b\r\n\r\n\
            --b\r\nContent-Type: text/html\r\n\r\n<img src=\"cid:logo@mail\">\r\n\
            --b\r\nContent-Type: image/png; name=logo.png\r\nContent-ID: <logo@mail>\r\n\
            Content-Transfer-Encoding: base64\r\n\r\nUE5H\r\n\
            --b\r\nContent-Type: application/pdf; name=plan.pdf\r\n\r\nPDF\r\n--b--\r\n";

        let message = MimeParser
            .parse(raw.as_bytes(), None, ReadStage::Complete)
            .expect("a message");

        let html = message.html.expect("a designed version");
        assert_eq!(html.images.len(), 1);
        assert_eq!(html.images[0].content_id, "logo@mail");
        assert_eq!(html.images[0].data, b"PNG");
        assert_eq!(message.content.attachments.len(), 1);
        assert_eq!(message.content.attachments[0].name, "plan.pdf");
    }
}
