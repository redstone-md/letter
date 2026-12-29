//! From the values of a case to the words on screen. The rules read one
//! version of a message; the page may show another one.

use gpui::App;
use letter_core::{SourceRange, TextPart};
use letter_html::{Mark, Phrase};
use letter_mail::MessageId;

use super::{Reader, dossier::Letter, marked_text::Marked, wire::MarkId};

impl Reader {
    fn sources(&self) -> impl Iterator<Item = (MarkId, MessageId, SourceRange)> {
        let lines = self.lines.iter().zip(0..);
        lines.filter_map(|(line, id)| {
            let source = line.source.as_ref()?;
            Some((id, source.message, source.range))
        })
    }

    fn phrase(&self, message: MessageId, range: SourceRange) -> Option<Phrase> {
        let dossier = self.dossier.as_ref()?;
        let letters = dossier.case.iter().flat_map(|file| &file.letters);
        let mut same = letters.filter(|(id, _)| *id == message);
        let letter = dossier
            .letters
            .get(&message)
            .or_else(|| Some(&same.next()?.1))?;
        Phrase::cut(letter.content.text_of(range.part)?, range.start..range.end)
    }

    /// Where the words stand in a text. A subject may show the words of any
    /// message, because the thread has only one.
    pub(super) fn marks_in(
        &self,
        message: Option<MessageId>,
        part: TextPart,
        text: &str,
    ) -> Vec<Marked> {
        let is_subject = part == TextPart::Subject;
        self.sources()
            .filter(|(_, from, range)| {
                (range.part == TextPart::Subject) == is_subject
                    && message.is_none_or(|message| message == *from)
            })
            .filter_map(|(id, from, source)| {
                let range = if source.part == part && message.is_some() {
                    source.start..source.end
                } else {
                    self.phrase(from, source)?.find(text)?
                };
                Some(Marked {
                    id,
                    range,
                    is_active: self.card.active() == Some(id),
                })
            })
            .collect()
    }

    /// The same for a page that its sender designed.
    pub(super) fn page_marks(&self, message: MessageId) -> Vec<Mark> {
        self.sources()
            .filter(|(_, from, range)| *from == message && range.part != TextPart::Subject)
            .filter_map(|(id, from, range)| {
                let phrase = self.phrase(from, range)?;
                Some(Mark { id, phrase })
            })
            .collect()
    }

    /// Whether the message is shown as a page that does not have these words.
    pub(super) fn hides_words(&self, message: MessageId, id: MarkId, cx: &App) -> bool {
        let letter = self.letters.open_page(message);
        let letter = letter.filter(|_| !self.shows_text(message, cx));
        letter.is_some_and(|letter| letter.read(cx).lacks(id))
    }

    pub(super) fn letter_of(&self, message: MessageId) -> Option<&Letter> {
        self.dossier.as_ref()?.letters.get(&message)
    }
}
