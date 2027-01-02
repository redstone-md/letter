use std::{ops::Range, rc::Rc};

use gpui::{AnyElement, Context, Div, SharedString, Window, div, prelude::*};
use letter_core::{Alternative, AlternativeKind, TextPart};
use letter_mail::{Message, ReplyText};
use rust_i18n::t;

use super::{
    Reader, arriving::waiting_text, dossier::Letter, link_card::Destination, message_head::AVATAR,
    received_files,
};
use crate::{
    restoring::with_words,
    shared::{
        dates::DateLabel,
        palette::Palette,
        patience::Sign,
        ui::{Avatar, FilledIn, TypeScale, dp, inner_ring, linked_text, rows_in_sight},
    },
    translation::kept_line,
};

/// Longer lines are tiring to read.
pub(super) const TEXT: f32 = 680.;

/// A folded message.
const FOLDED: f32 = 44.;

impl Reader {
    /// Messages of the thread on one line each. A long conversation has
    /// hundreds.
    pub(super) fn folded_messages(places: Range<usize>, cx: &Context<Self>) -> AnyElement {
        let (start, count) = (places.start, places.len());
        rows_in_sight(cx.entity(), count, dp(FOLDED), move |this, shown, cx| {
            let shown = start + shown.start..start + shown.end;
            let thread = this.session.read(cx).mail.thread.clone();
            let messages = thread.get(shown.clone()).unwrap_or_default();
            let messages = shown.zip(messages);
            messages
                .map(|(index, message)| this.folded_message(index, message, cx))
                .collect()
        })
        .into_any_element()
    }

    fn folded_message(
        &mut self,
        index: usize,
        message: &Message,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let id = ("folded", message.id.0 as u64);
        let message_id = message.id;
        // A long conversation would be split again for every frame.
        let preview = self.previews.entry(message.id);
        let preview = preview.or_insert_with(|| first_line(&message.body)).clone();
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(t!("mail.expand").into_owned())
            .h(dp(FOLDED))
            .flex()
            .items_center()
            .gap(dp(12.))
            .when(index > 0, |this| {
                this.border_t_1().border_color(palette.border)
            })
            .hover(|style| style.bg(palette.hover))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.unfolded.insert(message_id);
                cx.notify();
            }))
            .child(
                div()
                    .w(dp(AVATAR))
                    .flex()
                    .flex_none()
                    .justify_center()
                    .child(Avatar::new(message.from.display_name().to_owned(), 22.)),
            )
            .child(
                div()
                    .flex_none()
                    .child(message.from.display_name().to_owned()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.muted)
                    .child(preview),
            )
            .child(
                div()
                    .flex_none()
                    .pr_2()
                    .type_note()
                    .text_color(palette.muted)
                    .child(DateLabel::new(message.sent_at).short()),
            )
            .into_any_element()
    }

    pub(super) fn open_message(
        &mut self,
        index: usize,
        message: &Message,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let palette = Palette::of(cx);
        let body = match self.unshown(message, cx) {
            Some(words) => Some(words.mt(dp(12.))),
            None => self.message_body(index, message, window, cx),
        };
        let is_opened = self.session.read(cx).mail.selected == Some(message.id);
        let is_late = self.sign == Sign::Shown && self.dossier.is_none() && is_opened;
        let waiting = (is_late && body.is_none()).then(|| waiting_text(cx));
        // The parts of a sealed letter say nothing; its original can be saved.
        // Files below a text that is not there yet would be pushed down by it.
        let is_sealed = self.letter_of(message.id).is_some_and(Letter::is_encrypted);
        let is_known = self.dossier.is_some() || body.is_some();
        let files = (is_known && !is_sealed).then(|| self.files_of(message, cx));
        let files = files.flatten();
        let notes = self.message_notes(message, cx);
        let rows = self.link_rows(message.id, cx);
        div()
            .py(dp(16.))
            .flex()
            .flex_col()
            .when(index > 0, |this| {
                this.border_t_1().border_color(palette.border)
            })
            .child(self.message_header(index, message, cx))
            .when(!notes.is_empty(), |this| {
                this.child(
                    div()
                        .pt(dp(12.))
                        .flex()
                        .flex_col()
                        .gap(dp(6.))
                        .children(notes),
                )
            })
            .children(body.map(|it| it.debug_selector(|| format!("text {}", message.id.0))))
            .children(waiting)
            .children(kept_line(message.id, &self.session, cx))
            .children(files)
            .when(!rows.is_empty(), |this| {
                this.child(div().pt(dp(8.)).type_body().children(rows))
            })
    }

    fn files_of(&self, message: &Message, cx: &Context<Self>) -> Option<Div> {
        let reader = cx.entity().downgrade();
        let id = message.id;
        // A file of a sender who is not confirmed asks first, like a link.
        let open = move |index: usize, name: &str, cx: &mut gpui::App| {
            let to = Destination::File(index, name.to_owned());
            reader.update(cx, |this, cx| this.follow(id, to, cx)).ok();
        };
        received_files(message, &self.session, open, cx)
    }

    fn message_body(
        &mut self,
        index: usize,
        message: &Message,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        // Earlier messages of the thread are above, so quotes only repeat them.
        if let Some(letter) = self.letter(message, index > 0, window, cx) {
            return Some(div().pt(dp(12.)).child(letter));
        }
        let text = div().pt(dp(16.)).max_w(dp(TEXT));
        let original = self.letter_of(message.id).and_then(shown_text);
        if let Some(mut shown) = self.translated_text(message.id).or(original).cloned() {
            let mut signs = self.signs_of(message.id, &shown, cx);
            let is_original = self.translated_text(message.id).is_none();
            if is_original && let Some(mended) = self.mended(message.id, &shown.text, cx) {
                signs = Rc::new(signs.mended(&mended));
                shown = with_words(&shown, &mended);
            }
            let part = TextPart::from(shown.kind);
            let marks = self.marks_unless_translated(message.id, part, &shown.text, cx);
            let missing = signs.missing(&t!("letter.links_of_design"));
            let missing = missing.map(|(words, signs)| {
                let id = format!("missing-{}", message.id.0).into();
                let words = self.marked_text(id, message.id, words, Vec::new(), signs, cx);
                words.pt(dp(14.)).type_letter()
            });
            let passages = self.passages(message.id, &shown, &marks, &signs, cx);
            return Some(text.child(passages).children(missing));
        }
        // Letters with files often have no text.
        let words = ReplyText::split(&message.body).fresh;
        let is_known = self.letter_of(message.id).is_some();
        // What stands above the text comes with the dossier, and so does the
        // text: it would be pushed down a moment later.
        let has_words = self.dossier.is_some() && !is_known && !words.trim().is_empty();
        has_words.then(|| {
            text.type_letter().child(linked_text(
                ("body", index),
                words,
                &FilledIn::default(),
                cx,
            ))
        })
    }
}

/// What a folded mail shows of its text.
fn first_line(body: &str) -> SharedString {
    let text = ReplyText::split(body);
    let line = text.fresh.lines().find(|line| !line.trim().is_empty());
    line.unwrap_or_default().to_owned().into()
}

/// The text version, or what a reader of the design would see.
pub(super) fn shown_text(letter: &Letter) -> Option<&Alternative> {
    let kinds = [AlternativeKind::Plain, AlternativeKind::Html];
    kinds
        .iter()
        .filter_map(|kind| letter.content.alternative(*kind))
        .find(|text| !text.text.trim().is_empty())
}
