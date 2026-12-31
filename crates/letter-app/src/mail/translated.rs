//! The open mail in another language: orders what is on the screen and puts
//! the words in its place as they come.

use gpui::Context;
use letter_core::{Alternative, TextPart};
use letter_html::NewWords;
use letter_mail::{Message, MessageId};
use letter_translate::Paragraph;

use super::{Reader, message_view::shown_text, passage::Passage};
use crate::translation::{TranslatedText, Translations, text_in};

impl Reader {
    /// Looks at the thread again when a translation changed somewhere.
    pub(super) fn follow_translations(&mut self, cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, cx| session.hear_languages(cx));
        let translations = self.session.read(cx).area::<Translations>();
        let revision = translations.map(|translations| translations.revision);
        if revision != self.letters.translated_at {
            self.letters.translated_at = revision;
            self.translate_open(cx);
        }
    }

    /// Also when the views changed and the translations did not.
    pub(super) fn translate_open(&mut self, cx: &mut Context<Self>) {
        let thread = &self.session.read(cx).mail.thread;
        let messages: Vec<_> = thread.iter().map(|it| (it.id, it.has_html)).collect();
        for (id, has_html) in messages {
            self.translate_message(id, has_html, cx);
        }
    }

    fn translate_message(&mut self, id: MessageId, has_html: bool, cx: &mut Context<Self>) {
        let is_shown = self
            .translations(cx)
            .is_some_and(|it| it.shown(id).is_some());
        let is_page = has_html && !self.shows_text(id, cx) && !self.has_no_design(id, cx);
        // Only one of the two versions is on the screen.
        let mut missing = match is_page && is_shown {
            true => self.words_of_page(id, cx),
            false => self.restore_page(id, cx),
        };
        missing.extend(match !is_page && is_shown {
            true => self.words_of_text(id, cx),
            false => self.restore_text(id),
        });
        if !is_shown {
            return;
        }
        let subject = self.session.read(cx).mail.thread.iter();
        let mut subject = subject
            .filter(|it| it.id == id)
            .map(|it| it.subject.clone());
        let subject = Paragraph {
            text: subject.next().unwrap_or_default(),
            links: Vec::new(),
        };
        let is_known = self
            .translations(cx)
            .is_some_and(|it| it.words(id, &subject).is_some());
        if !is_known && subject.text.contains(char::is_alphabetic) {
            missing.insert(0, subject);
        }
        self.session
            .update(cx, |session, cx| session.want_words(id, missing, cx));
        cx.notify();
    }

    fn translations<'a>(&self, cx: &'a Context<Self>) -> Option<&'a Translations> {
        self.session.read(cx).area::<Translations>()
    }

    /// Returns what the page still says in the language of its sender.
    fn words_of_page(&mut self, id: MessageId, cx: &mut Context<Self>) -> Vec<Paragraph> {
        let Some(letter) = self.letters.open_page(id).cloned() else {
            return Vec::new();
        };
        let passages = letter.update(cx, |letter, cx| letter.passages(cx).to_vec());
        let Some(translations) = self.translations(cx) else {
            return Vec::new();
        };
        let mut words = Vec::new();
        let mut missing = Vec::new();
        for passage in passages {
            let paragraph = Paragraph {
                text: passage.text.clone(),
                links: passage.links.clone(),
            };
            match translations.words(id, &paragraph) {
                Some(translated) => words.push(NewWords {
                    passage,
                    text: translated.text.clone(),
                    links: translated.links.clone(),
                }),
                None if paragraph.text.contains(char::is_alphabetic) => missing.push(paragraph),
                None => {}
            }
        }
        letter.update(cx, |letter, _| letter.put(words));
        missing
    }

    fn restore_page(&self, id: MessageId, cx: &mut Context<Self>) -> Vec<Paragraph> {
        if let Some(letter) = self.letters.open_page(id).cloned() {
            letter.update(cx, |letter, _| letter.put(Vec::new()));
        }
        Vec::new()
    }

    fn words_of_text(&mut self, id: MessageId, cx: &Context<Self>) -> Vec<Paragraph> {
        let Some(original) = self.letter_of(id).and_then(shown_text) else {
            return Vec::new();
        };
        let Some(translations) = self.translations(cx) else {
            return Vec::new();
        };
        let passages = Passage::all_of(original).into_iter().enumerate();
        let open = passages.filter(|(index, passage)| {
            !passage.folds() || self.unfolded_passages.contains(&(id, *index))
        });
        let open: Vec<_> = open.map(|(_, passage)| passage.range).collect();
        let translated = TranslatedText::new(translations, id, original, &open);
        self.letters.translated.insert(id, translated.text);
        // The links stand elsewhere now.
        self.letters.signs.remove(&id);
        translated.missing
    }

    fn restore_text(&mut self, id: MessageId) -> Vec<Paragraph> {
        if self.letters.translated.remove(&id).is_some() {
            self.letters.signs.remove(&id);
        }
        Vec::new()
    }

    /// The text of a message as far as it is translated.
    pub(super) fn translated_text(&self, id: MessageId) -> Option<&Alternative> {
        self.letters.translated.get(&id)
    }

    /// Whether other words than those of the sender are on the screen. The
    /// marks of the case belong to his.
    pub(super) fn is_translated(&self, id: MessageId, cx: &Context<Self>) -> bool {
        self.translations(cx)
            .is_some_and(|it| it.shown(id).is_some())
    }

    pub(super) fn subject_in_place(&self, message: &Message, cx: &Context<Self>) -> Option<String> {
        let translations = self.translations(cx)?;
        translations.shown(message.id)?;
        Some(text_in(translations, message.id, &message.subject))
    }

    /// Marks of the case in a part of the mail, none in a translation.
    pub(super) fn marks_unless_translated(
        &self,
        message: MessageId,
        part: TextPart,
        text: &str,
        cx: &Context<Self>,
    ) -> Vec<super::marked_text::Marked> {
        if self.is_translated(message, cx) {
            return Vec::new();
        }
        let of = (part != TextPart::Subject).then_some(message);
        self.marks_in(of, part, text)
    }
}
