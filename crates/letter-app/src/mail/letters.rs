use std::collections::{HashMap, HashSet};

use gpui::{App, Context, Entity, Window, div, prelude::*, px};
use letter_core::Alternative;
use letter_mail::{FolderRole, Message, MessageId};
use rust_i18n::t;
use url::Url;

use super::{
    Reader,
    designed::{DesignedLetter, LetterEvent, LetterOptions},
    dossier::Trust,
    link_card::Destination,
    text_links::KnownSigns,
};
use crate::shared::{
    palette::Palette,
    ui::{IconButton, IconName, TypeScale},
};

/// Designed messages of the open thread, and how the user wants to see them.
#[derive(Default)]
pub struct Letters {
    open: HashMap<MessageId, Entity<DesignedLetter>>,
    /// Open letters of which only the beginning was here.
    partial: HashSet<MessageId>,
    /// Open letters that may load their pictures.
    pub(super) loading: HashSet<MessageId>,
    /// Shown the other way than the settings say: as text, or as a page.
    switched: HashSet<MessageId>,
    with_pictures: HashSet<MessageId>,
    with_quotes: HashSet<MessageId>,
    pub(super) signs: HashMap<MessageId, KnownSigns>,
    /// Texts in another language, as far as they are here.
    pub(super) translated: HashMap<MessageId, Alternative>,
    /// The state of the translations and of the letters put back that the views
    /// were brought to.
    pub(super) translated_at: (Option<u64>, Option<u64>),
    /// The address of a link in a text, under the pointer or the keyboard.
    pub(super) pointed: Option<String>,
}

impl Letters {
    /// The page of a message, also when only its words are shown.
    pub(super) fn open_page(&self, message: MessageId) -> Option<&Entity<DesignedLetter>> {
        self.open.get(&message)
    }
}

impl Reader {
    /// Where the link leads that the pointer or the keyboard is on. It often
    /// claims to lead elsewhere.
    pub(super) fn link_target(&self, cx: &App) -> Option<gpui::Div> {
        let palette = Palette::of(cx);
        let pages = self.letters.open.iter();
        // A page behind its text still knows the last link it was on.
        let mut pages = pages.filter(|(id, _)| !self.shows_text(**id, cx));
        let on_page = pages.find_map(|(_, letter)| letter.read(cx).target().map(str::to_owned));
        let link = on_page.or_else(|| self.letters.pointed.clone())?;
        Some(
            div()
                .absolute()
                .bottom_2()
                .left_2()
                .max_w(gpui::relative(0.9))
                .px_2()
                .py_1()
                .rounded(px(6.))
                .bg(palette.raised)
                .border_1()
                .border_color(palette.border)
                .type_note()
                .text_color(palette.muted)
                .truncate()
                .child(link),
        )
    }

    /// The message as its sender designed it, if there is such a version and
    /// the user has not chosen plain text.
    pub(super) fn letter(
        &mut self,
        message: &Message,
        hides_quotes: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<DesignedLetter>> {
        if !message.has_html {
            return None;
        }
        let is_text = self.shows_text(message.id, cx);
        let letter = match self.letters.open.get(&message.id) {
            Some(letter) => {
                let letter = letter.clone();
                let options = self.letter_options(message, hides_quotes, cx);
                let is_complete = !message.state.is_partial();
                let has_grown = is_complete && self.letters.partial.remove(&message.id);
                // The sender is looked at while the page opens already.
                let is_allowed =
                    options.loader.is_some() && !self.letters.loading.contains(&message.id);
                if has_grown || is_allowed {
                    self.open_again(&letter, options, cx);
                } else {
                    letter.update(cx, |letter, _| letter.can_trust = options.can_trust);
                }
                letter
            }
            None => self.open_letter(message, hides_quotes, cx),
        };
        if is_text {
            // The page knows the headings and links of the text.
            letter.update(cx, |letter, cx| letter.read_only(window, cx));
            return None;
        }
        let marks = if self.is_translated(message.id, cx) {
            Vec::new()
        } else {
            self.page_marks(message.id, cx)
        };
        let (active, wire) = (self.card.active(), self.wire.clone());
        letter.update(cx, |letter, cx| letter.mark(marks, active, &wire, cx));
        (!letter.read(cx).has_failed()).then_some(letter)
    }

    fn open_letter(
        &mut self,
        message: &Message,
        hides_quotes: bool,
        cx: &mut Context<Self>,
    ) -> Entity<DesignedLetter> {
        let options = self.letter_options(message, hides_quotes, cx);
        if options.loader.is_some() {
            self.letters.loading.insert(message.id);
        }
        let letter = cx.new(|cx| DesignedLetter::new(options, cx));
        cx.observe(&letter, |_, _, cx| cx.notify()).detach();
        self.letters.open.insert(message.id, letter.clone());
        if message.state.is_partial() {
            self.letters.partial.insert(message.id);
        }
        let message = message.clone();
        cx.subscribe(&letter, move |this, letter, event, cx| {
            match event {
                LetterEvent::Follow(link) => return this.follow_page_link(message.id, link, cx),
                LetterEvent::Opened | LetterEvent::Passages => return this.translate_open(cx),
                LetterEvent::ShowPictures => {
                    this.letters.with_pictures.insert(message.id);
                }
                LetterEvent::TrustSender => this.session.update(cx, |session, cx| {
                    session.change_settings(cx, |settings| {
                        settings.pictures.trust(&message.from.email);
                    });
                }),
                LetterEvent::ShowQuotes => {
                    this.letters.with_quotes.insert(message.id);
                }
            }
            let options = this.letter_options(&message, hides_quotes, cx);
            this.open_again(&letter, options, cx);
            let loaded = &this.letters.loading;
            this.answer
                .update(cx, |answer, cx| answer.show_pictures_of(loaded, cx));
        })
        .detach();
        letter
    }

    fn open_again(
        &mut self,
        letter: &Entity<DesignedLetter>,
        options: LetterOptions,
        cx: &mut Context<Self>,
    ) {
        if options.loader.is_some() {
            self.letters.loading.insert(options.message);
        }
        letter.update(cx, |letter, cx| letter.open(options, cx));
    }

    fn letter_options(&self, message: &Message, hides_quotes: bool, cx: &App) -> LetterOptions {
        let session = self.session.read(cx);
        // A picture in spam would confirm that the address is in use.
        let is_spam = session
            .mail
            .folders
            .iter()
            .any(|folder| folder.id == message.folder && folder.role == FolderRole::Spam);
        // Neither would a stranger behind a known name learn that it was opened.
        let is_guarded = is_spam || self.trust(message.id) != Trust::Confirmed;
        let is_trusted = !is_guarded && session.settings.pictures.allows(&message.from.email);
        let is_drawn = !self.shows_text(message.id, cx);
        let shows_pictures = is_trusted || self.letters.with_pictures.contains(&message.id);
        LetterOptions {
            message: message.id,
            store: session.services.store.clone(),
            engine: session.services.pages.clone(),
            loader: (is_drawn && shows_pictures).then(|| session.services.pictures.clone()),
            can_trust: !is_guarded,
            hides_quotes: hides_quotes && !self.letters.with_quotes.contains(&message.id),
        }
    }

    /// The link says more than its target when it stands on other words.
    fn follow_page_link(&mut self, id: MessageId, target: &str, cx: &mut Context<Self>) {
        let links = self
            .letter_of(id)
            .into_iter()
            .flat_map(|letter| &letter.content.alternatives)
            .flat_map(|part| &part.links);
        // Several links may lead there; one that says something else counts.
        let named = links
            .filter(|link| normal_address(&link.target) == target)
            .map(|link| Destination::link(target, Some(&link.label)));
        let plain = Destination::link(target, None);
        let to = named.into_iter().find(|to| *to != plain).unwrap_or(plain);
        self.follow(id, to, cx);
    }

    /// Whether the design of a message was tried and could not be drawn.
    pub(super) fn has_no_design(&self, id: MessageId, cx: &App) -> bool {
        let letter = self.letters.open.get(&id);
        letter.is_some_and(|letter| letter.read(cx).has_failed())
    }

    /// Shows the text version, in which every word can be marked.
    pub(super) fn show_as_text(&mut self, id: MessageId, cx: &mut Context<Self>) {
        if !self.shows_text(id, cx) {
            self.switch_version(id, cx);
        }
    }

    pub(super) fn shows_text(&self, id: MessageId, cx: &App) -> bool {
        let is_usual = self.session.read(cx).settings.reading.always_text;
        is_usual != self.letters.switched.contains(&id)
    }

    fn switch_version(&mut self, id: MessageId, cx: &mut Context<Self>) {
        if !self.letters.switched.remove(&id) {
            self.letters.switched.insert(id);
        }
        self.letters.pointed = None;
        self.translate_open(cx);
        cx.notify();
    }

    /// Switches between the designed and the text version.
    pub(super) fn version_button(
        &self,
        index: usize,
        message: &Message,
        cx: &Context<Self>,
    ) -> Option<IconButton> {
        let id = message.id;
        if !message.has_html || self.has_no_design(id, cx) {
            return None;
        }
        // Separate ids, so that the tooltip changes with the button.
        let button = if self.shows_text(id, cx) {
            let label = t!("action.show_design");
            IconButton::new(("show-design", index), IconName::Design, label)
        } else {
            let label = t!("action.show_text");
            IconButton::new(("show-text", index), IconName::Text, label)
        };
        Some(button.on_click(cx.listener(move |this, _, _, cx| {
            this.switch_version(id, cx);
        })))
    }
}

/// The page gives addresses in this form, the mail as they were written.
pub(super) fn normal_address(written: &str) -> String {
    Url::parse(written.trim()).map_or_else(|_| written.to_owned(), Into::into)
}
