mod alphabet;
mod alternatives;
mod calendar;
mod calendar_time;
mod charset;
mod draft;
mod failure;
mod files;
mod headers;
pub(crate) mod html;
mod latin;
mod links;
mod meeting_notes;
pub(crate) mod misread;
mod names;
mod protected;
mod reading;
mod received;
mod sense;
mod tidy;
mod words;

use calcard::icalendar::ICalendar;
use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{Arrival, ArrivalSource, Gap, MessageContent, Protection};
use mail_parser::{Message, MessageParser, MessageRef, PartFlags};

pub(crate) use self::draft::FoundDraft;
use self::{
    alternatives::{Displayed, markup_of},
    calendar::{calendar_of, invitation_in, is_calendar},
    failure::failure_of,
    files::Files,
    headers::headers_of,
    protected::{is_wrapped, protection_of},
    reading::Reading,
    received::arrival_in,
};
use crate::domain::{
    message::{AttachedFile, HtmlBody, IncomingMessage, ReadStage},
    reply_text::Stance,
};

/// Levels of parts inside parts (specification 5.2). Deeper ones are files.
const MAX_DEPTH: usize = 20;
/// Every file can be saved up to this number, although fewer are examined.
const MAX_PARTS: usize = 2000;
/// Files named as not read when the message says nothing itself.
const MAX_NAMED_FILES: usize = 5;
/// A `Date` this much older than the arrival comes from a clock that was not
/// set, as in many servers and routers that report their own failure.
const MAX_AGE: TimeDelta = TimeDelta::days(30);

/// Turns RFC 5322 bytes into a message, whatever is wrong with them. The work
/// grows with the length of the message only.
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
        let parsed = Self::open(raw)?;
        let root = parsed.root();
        let mut reading = Reading::default();
        let mut content = headers_of(root, &mut reading);
        let arrival = Arrival::decide(arrival_in(&content.trace), internal_date);
        let sent_at = Self::list_date(&content, arrival);
        let rfc_id = content.message_id.clone().unwrap_or_else(|| {
            let digest = &content.header_digest;
            format!("{digest}@letter.invalid")
        });
        if root.headers().is_empty() {
            reading.miss(Gap::Unreadable);
        }
        if Self::reached_limit(&parsed) {
            reading.miss(Gap::TooLarge);
        }

        let mut body = String::new();
        let mut html = None;
        if stage == ReadStage::Headers {
            reading.miss(Gap::TextMissing);
        } else {
            let markup = markup_of(root);
            let files = Files::new(root, markup.as_deref());
            let displayed = Displayed::read(root, Stance::of(&content), stage, &mut reading);
            content.attachments = files.list();
            content.embedded = files.embedded();
            (content.calendar, content.meetings) =
                calendar_of(root, stage == ReadStage::Complete, &mut reading);
            content.failure = failure_of(root);
            Self::miss_files(root, &content, displayed.has_text(), &mut reading);
            content.alternatives = displayed.alternatives;
            body = displayed.body;
            html = markup.map(|markup| HtmlBody {
                markup,
                images: files.pictures(),
            });
        }
        content.protection = protection_of(root, &content.alternatives);
        if content.protection == Protection::Encrypted {
            reading.miss(Gap::Encrypted);
        }
        match stage {
            ReadStage::Excerpt => reading.miss(Gap::MiddleMissing),
            ReadStage::Cut => reading.miss(Gap::Cut),
            ReadStage::Headers | ReadStage::Complete => {}
        }
        content.gaps = reading.into_gaps();
        Some(IncomingMessage {
            rfc_id,
            sent_at,
            arrival,
            body,
            html,
            content,
        })
    }

    /// The attached file at a position in `Message::attachments`.
    pub fn attached_file(self, raw: &[u8], index: usize) -> Option<AttachedFile> {
        let parsed = Self::open(raw)?;
        let markup = markup_of(parsed.root());
        Files::new(parsed.root(), markup.as_deref()).get(index)
    }

    /// The calendar that invites to a meeting, as its organiser wrote it.
    pub(crate) fn invitation(self, raw: &[u8]) -> Option<ICalendar> {
        invitation_in(Self::open(raw)?.root())
    }

    fn open(raw: &[u8]) -> Option<Message<'_>> {
        // An empty line before the headers would turn them into text.
        MessageParser::new()
            .max_depth(MAX_DEPTH)
            .max_parts(MAX_PARTS)
            .parse(raw.trim_ascii_start())
    }

    fn reached_limit(message: &Message<'_>) -> bool {
        let limits = [
            PartFlags::LIMIT_REACHED,
            PartFlags::NESTING_LIMIT,
            PartFlags::HEADER_LIMIT,
        ];
        message
            .parts()
            .any(|part| limits.iter().any(|limit| part.flags().intersects(*limit)))
    }

    /// A date from the future would pin the message to the top forever, one
    /// from 1970 would hide a new message at the bottom.
    fn list_date(content: &MessageContent, arrival: Arrival) -> DateTime<Utc> {
        let latest = arrival.at.unwrap_or_else(Utc::now);
        // Imported mail has only the day of the import, which says nothing.
        let arrived_now = arrival.source == ArrivalSource::Received && !arrival.is_uncertain;
        content
            .written_at
            .filter(|date| *date <= latest + TimeDelta::days(1))
            .filter(|date| !arrived_now || *date >= latest - MAX_AGE)
            .unwrap_or(latest)
    }

    /// A file matters to the rules when it stands in place of the text. Whether
    /// the text points to one is decided there.
    fn miss_files(
        message: MessageRef<'_>,
        content: &MessageContent,
        has_text: bool,
        reading: &mut Reading,
    ) {
        if has_text && !message.parts().any(|part| is_wrapped(&part)) {
            return;
        }
        let invitations = message.parts().filter(is_calendar).count();
        if content.calendar.len() >= invitations.max(1) {
            return;
        }
        let attached = content
            .attachments
            .iter()
            .filter(|file| !file.is_signature())
            .map(|file| file.name.clone());
        // A scanned letter often stands in the page itself.
        let pictures = content.embedded.iter().map(|file| file.name.clone());
        for name in attached.chain(pictures).take(MAX_NAMED_FILES) {
            reading.miss(Gap::File(name));
        }
    }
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
