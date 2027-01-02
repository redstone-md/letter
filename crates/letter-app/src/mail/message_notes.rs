//! What stands above a text: a sender who is not confirmed, a mail that the
//! server lost, and what Letter cannot show.

use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};
use letter_core::Gap;
use letter_mail::Message;
use rust_i18n::t;

use super::{
    Reader,
    dossier::{Letter, Trust},
    link_card::trust_words,
};
use crate::{
    at_hand::{at_hand_line, sender_domain},
    restoring::lost_letters_line,
    session::not_answered,
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconName, TypeScale, Working, dp, icon},
    },
    translation::translation_line,
};

impl Reader {
    pub(super) fn message_notes(&self, message: &Message, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(letter) = self.letter_of(message.id) else {
            return Vec::new();
        };
        let trust = letter.trust();
        let doubt = matches!(trust, Trust::Unconfirmed | Trust::Contradicted).then(|| {
            let words = format!("{}. {}", trust_words(trust), t!("letter.links_shown"));
            FaultLine::new(words).into_any_element()
        });
        let lost = letter.is_lost.then(|| self.lost(message, cx));
        let elsewhere = answers_to(letter).map(|address| {
            let words = t!("letter.answers_elsewhere", address = address);
            note(IconName::Reply, words.into_owned(), cx)
        });
        let undrawn = self
            .has_no_design(message.id, cx)
            .then(|| note(IconName::Info, t!("letter.no_design").into_owned(), cx));
        let broken = letter
            .has_gap(&Gap::BrokenCalendar)
            .then(|| note(IconName::Calendar, t!("meeting.broken").into_owned(), cx));
        let newsletter = self.newsletter_note(message, cx);
        let at_hand = letter.at_hand.as_ref().and_then(|offer| {
            let from = sender_domain(&message.from.email);
            at_hand_line(message.id, offer, from, &self.session)
        });
        let lacking = lost_letters_line(message, letter.lacks_letters, &self.session, cx);
        let lacking = lacking.map(IntoElement::into_any_element);
        // Below every doubt: a translation must not cover one.
        let translation = translation_line(message, &self.session, cx);
        let translation = translation.map(IntoElement::into_any_element);
        [
            doubt,
            at_hand,
            lost,
            elsewhere,
            undrawn,
            broken,
            newsletter,
            lacking,
            translation,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn lost(&self, message: &Message, cx: &Context<Self>) -> AnyElement {
        let line = FaultLine::new(t!("letter.lost").into_owned());
        // A settled mail needs no copy on the server any more.
        let session = self.session.read(cx);
        let is_unclear = session.attention.unclear_row(&message.key).is_some();
        if !is_unclear && !session.can_finish() {
            return line.into_any_element();
        }
        let id = SharedString::from(format!("restore-{}", message.id.0));
        let message = message.id;
        let mail = &self.session.read(cx).mail;
        let (is_restored, is_busy) = (
            mail.restored.contains(&message),
            mail.restoring.contains(&message),
        );
        line.action(
            Button::new(id, t!("letter.restore"))
                .small()
                .disabled(is_restored)
                .busy(is_busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.with_message(message, cx, |session, message, cx| {
                        session.restore_to_inbox(message, cx);
                    });
                })),
        )
        .into_any_element()
    }

    /// Stands in the place of a text that cannot be shown.
    pub(super) fn unshown(&self, message: &Message, cx: &Context<Self>) -> Option<Div> {
        let letter = self.letter_of(message.id)?;
        if letter.is_encrypted() {
            return Some(self.sealed(message, IconName::Lock, "letter.encrypted", cx));
        }
        if letter.has_gap(&Gap::Unreadable) {
            return Some(self.sealed(message, IconName::Alert, "letter.unreadable", cx));
        }
        if !letter.has_gap(&Gap::TextMissing) {
            return None;
        }
        if let Some(fetched) = self.session.read(cx).mail.downloading.of(message.id) {
            let id = ("text-loading", message.id.0 as u64);
            let words = t!("letter.loading");
            let sign = if fetched.is_silent {
                Working::new(id, not_answered(&words)).standing()
            } else {
                Working::new(id, words).patient()
            };
            return Some(div().child(sign));
        }
        Some(
            div()
                .text_color(Palette::of(cx).muted)
                .child(t!("letter.offline").into_owned()),
        )
    }

    fn sealed(&self, message: &Message, symbol: IconName, words: &str, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let id = SharedString::from(format!("original-{}", message.id.0));
        let message = message.id;
        div()
            .p(dp(16.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(12.))
            .rounded(px(10.))
            .bg(palette.raised)
            .type_body()
            .child(icon(symbol, dp(20.), palette.ink))
            .child(div().flex_1().min_w(dp(200.)).child(t!(words).into_owned()))
            .child(
                Button::new(id, t!("letter.save_original"))
                    .icon(IconName::Download)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_message(message, cx, |session, message, cx| {
                            session.save_original(message, cx);
                        });
                    })),
            )
    }
}

/// The address an answer goes to, when it belongs to somebody else.
fn answers_to(letter: &Letter) -> Option<String> {
    let facts = letter.facts.as_ref()?;
    let address = letter.content.reply_to.first()?;
    facts
        .sender
        .answers_go_elsewhere
        .then(|| address.email.clone())
}

fn note(symbol: IconName, words: String, cx: &Context<Reader>) -> AnyElement {
    let palette = Palette::of(cx);
    div()
        .min_h(dp(28.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .type_body()
        .text_color(palette.muted)
        .child(icon(symbol, dp(16.), palette.muted))
        .child(div().flex_1().min_w_0().child(words))
        .into_any_element()
}
