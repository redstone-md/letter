use std::rc::Rc;

use gpui::{AnyElement, ClipboardItem, Context, Div, FontWeight, Window, div, prelude::*};
use letter_attention::MailKind;
use letter_core::{Alternative, AlternativeKind, TextPart};
use letter_mail::{Message, ReplyText};
use rust_i18n::t;

use super::{
    Reader, dossier::Letter, link_card::Destination, list::slots::sender_symbol, received_files,
};
use crate::{
    restoring::with_words,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{
            Avatar, FilledIn, IconButton, IconName, TypeScale, dp, icon, inner_ring, linked_text,
        },
    },
    translation::kept_line,
};

const AVATAR: f32 = 36.;
/// Longer lines are tiring to read.
const TEXT: f32 = 680.;

impl Reader {
    /// An earlier message of the thread on one line.
    pub(super) fn folded_message(
        index: usize,
        message: &Message,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let id = ("folded", message.id.0 as u64);
        let message_id = message.id;
        let text = ReplyText::split(&message.body);
        let preview = text.fresh.lines().find(|line| !line.trim().is_empty());
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(t!("mail.expand").into_owned())
            .h(dp(44.))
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
                    .child(preview.unwrap_or_default().to_owned()),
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
        // The parts of a sealed letter say nothing; its original can be saved.
        let is_sealed = self.letter_of(message.id).is_some_and(Letter::is_encrypted);
        let files = (!is_sealed).then(|| self.files_of(message, cx)).flatten();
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

    fn message_header(&self, index: usize, message: &Message, cx: &Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        let recipients = message
            .recipients
            .iter()
            .map(|person| person.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        let mended = self.mended(message.id, &message.body, cx);
        let body = mended.map_or_else(|| message.body.clone(), |mended| mended.text.clone());
        let names = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(message.from.display_name().to_owned()),
                    )
                    // The address is always visible: a name proves nothing.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .type_note()
                            .text_color(palette.muted)
                            .child(message.from.email.clone()),
                    ),
            )
            .child(
                div()
                    .truncate()
                    .type_note()
                    .text_color(palette.muted)
                    .child(t!("mail.to", names = recipients).into_owned()),
            );
        div()
            .flex()
            .items_center()
            .gap(dp(12.))
            .child(self.sender_picture(message, cx))
            .child(names)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .pr_1()
                            .type_note()
                            .text_color(palette.muted)
                            .child(DateLabel::new(message.sent_at).full()),
                    )
                    .children(self.leave_button(index, message, cx))
                    .children(self.version_button(index, message, cx))
                    .child(
                        IconButton::new(("copy", index), IconName::Copy, t!("action.copy"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(body.clone()));
                            }),
                    )
                    .child(self.menu_button(index, message, cx)),
            )
    }

    /// People have initials, machines and shops an icon.
    fn sender_picture(&self, message: &Message, cx: &Context<Self>) -> AnyElement {
        let facts = self
            .letter_of(message.id)
            .and_then(|letter| letter.facts.as_ref());
        let symbol = facts.and_then(|facts| {
            let machine = (facts.kind == MailKind::Unknown).then_some(IconName::Mail);
            sender_symbol(facts.kind).or(machine)
        });
        let Some(symbol) = symbol else {
            let name = message.from.display_name().to_owned();
            return Avatar::new(name, AVATAR).into_any_element();
        };
        let palette = Palette::of(cx);
        div()
            .size(dp(AVATAR))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(palette.border_strong)
            .bg(palette.raised)
            .child(icon(symbol, dp(16.), palette.ink))
            .into_any_element()
    }
}

/// The text version, or what a reader of the design would see.
pub(super) fn shown_text(letter: &Letter) -> Option<&Alternative> {
    let kinds = [AlternativeKind::Plain, AlternativeKind::Html];
    kinds
        .iter()
        .filter_map(|kind| letter.content.alternative(*kind))
        .find(|text| !text.text.trim().is_empty())
}
