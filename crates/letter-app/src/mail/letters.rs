use std::collections::{HashMap, HashSet};

use gpui::{App, Context, Entity, div, prelude::*, px};
use letter_mail::{FolderRole, Message, MessageId};
use rust_i18n::t;

use super::{
    Reader,
    designed::{DesignedLetter, LetterEvent, LetterOptions},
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
    as_text: HashSet<MessageId>,
    with_pictures: HashSet<MessageId>,
    with_quotes: HashSet<MessageId>,
}

impl Letters {
    /// The address under the pointer. A link often claims to lead elsewhere.
    pub(super) fn link_target(&self, cx: &App) -> Option<gpui::Div> {
        let palette = Palette::of(cx);
        let link = self
            .open
            .values()
            .find_map(|letter| letter.read(cx).hovered.clone())?;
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
}

impl Reader {
    /// The message as its sender designed it, if there is such a version and
    /// the user has not chosen plain text.
    pub(super) fn letter(
        &mut self,
        message: &Message,
        hides_quotes: bool,
        cx: &mut Context<Self>,
    ) -> Option<Entity<DesignedLetter>> {
        if !message.has_html || self.letters.as_text.contains(&message.id) {
            return None;
        }
        let letter = match self.letters.open.get(&message.id) {
            Some(letter) => {
                let letter = letter.clone();
                let is_complete = !message.state.is_partial();
                if is_complete && self.letters.partial.remove(&message.id) {
                    let options = self.letter_options(message, hides_quotes, cx);
                    letter.update(cx, |letter, cx| letter.open(options, cx));
                }
                letter
            }
            None => self.open_letter(message, hides_quotes, cx),
        };
        (!letter.read(cx).has_failed()).then_some(letter)
    }

    fn open_letter(
        &mut self,
        message: &Message,
        hides_quotes: bool,
        cx: &mut Context<Self>,
    ) -> Entity<DesignedLetter> {
        let options = self.letter_options(message, hides_quotes, cx);
        let letter = cx.new(|cx| DesignedLetter::new(options, cx));
        cx.observe(&letter, |_, _, cx| cx.notify()).detach();
        self.letters.open.insert(message.id, letter.clone());
        if message.state.is_partial() {
            self.letters.partial.insert(message.id);
        }
        let message = message.clone();
        cx.subscribe(&letter, move |this, letter, event, cx| {
            match event {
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
            letter.update(cx, |letter, cx| letter.open(options, cx));
        })
        .detach();
        letter
    }

    fn letter_options(&self, message: &Message, hides_quotes: bool, cx: &App) -> LetterOptions {
        let session = self.session.read(cx);
        // A picture in spam would confirm that the address is in use.
        let is_spam = session
            .mail
            .folders
            .iter()
            .any(|folder| folder.id == message.folder && folder.role == FolderRole::Spam);
        let is_trusted = !is_spam && session.settings.pictures.allows(&message.from.email);
        let shows_pictures = is_trusted || self.letters.with_pictures.contains(&message.id);
        LetterOptions {
            message: message.id,
            store: session.services.store.clone(),
            engine: session.services.pages.clone(),
            loader: shows_pictures.then(|| session.services.pictures.clone()),
            can_trust: !is_spam,
            hides_quotes: hides_quotes && !self.letters.with_quotes.contains(&message.id),
        }
    }

    /// Switches between the designed and the text version.
    pub(super) fn version_button(
        &self,
        index: usize,
        message: &Message,
        cx: &Context<Self>,
    ) -> Option<IconButton> {
        let id = message.id;
        let has_failed = self
            .letters
            .open
            .get(&id)
            .is_some_and(|letter| letter.read(cx).has_failed());
        if !message.has_html || has_failed {
            return None;
        }
        // Separate ids, so that the tooltip changes with the button.
        let button = if self.letters.as_text.contains(&id) {
            let label = t!("action.show_design");
            IconButton::new(("show-design", index), IconName::Design, label)
        } else {
            let label = t!("action.show_text");
            IconButton::new(("show-text", index), IconName::Text, label)
        };
        Some(button.on_click(cx.listener(move |this, _, _, cx| {
            let letters = &mut this.letters;
            if !letters.as_text.remove(&id) {
                letters.as_text.insert(id);
                letters.open.remove(&id);
            }
            cx.notify();
        })))
    }
}
