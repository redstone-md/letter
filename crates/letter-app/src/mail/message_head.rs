//! From whom, to whom and when, above the text of each mail.

use gpui::{AnyElement, App, ClipboardItem, Context, Div, FontWeight, div, prelude::*};
use letter_attention::MailKind;
use letter_mail::{Address, Message, MessageId};
use rust_i18n::t;

use super::{Reader, list::slots::sender_symbol};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    ui::{Avatar, IconButton, IconName, TypeScale, dp, icon},
};

pub(super) const AVATAR: f32 = 36.;

impl Reader {
    pub(super) fn message_header(
        &self,
        index: usize,
        message: &Message,
        cx: &Context<Self>,
    ) -> Div {
        let palette = Palette::of(cx);
        let recipients = message
            .recipients
            .iter()
            .map(|person| person.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        let mended = self.mended(message.id, &message.body, cx);
        let body = mended.map_or_else(|| message.body.clone(), |mended| mended.text.clone());
        let to = t!("mail.to", names = recipients).into_owned();
        let picture = sender_picture(&message.from, self.kind_of(message.id, cx), cx);
        head(picture, names(&message.from, to, cx)).child(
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
                    IconButton::new(("copy", index), IconName::Copy, t!("action.copy")).on_click(
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(body.clone()));
                        },
                    ),
                )
                .child(self.menu_button(index, message, cx)),
        )
    }

    /// What the mail is about. A row of a list knows it before the mail was
    /// looked at, so the picture beside the name does not change.
    pub(super) fn kind_of(&self, id: MessageId, cx: &App) -> Option<MailKind> {
        let letter = self.letter_of(id);
        let facts = letter.and_then(|letter| letter.facts.as_ref());
        let rows = &self.session.read(cx).mail.rows;
        let row = || rows.get(id).map(|row| row.facts.kind);
        match letter {
            Some(_) => facts.map(|facts| facts.kind),
            None => row().filter(|kind| *kind != MailKind::Unknown),
        }
    }
}

/// The line itself. What stands at its end is the caller's.
pub(super) fn head(picture: impl IntoElement, names: Div) -> Div {
    div()
        .debug_selector(|| "head".into())
        .flex()
        .items_center()
        .gap(dp(12.))
        .child(picture)
        .child(names)
}

pub(super) fn names(from: &Address, to: String, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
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
                        .child(from.display_name().to_owned()),
                )
                // The address is always visible: a name proves nothing.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .type_note()
                        .text_color(palette.muted)
                        .child(from.email.clone()),
                ),
        )
        .child(
            div()
                .h(dp(16.))
                .truncate()
                .type_note()
                .text_color(palette.muted)
                .child(to),
        )
}

/// People have initials, machines and shops an icon.
pub(super) fn sender_picture(from: &Address, kind: Option<MailKind>, cx: &App) -> AnyElement {
    let symbol = kind.and_then(|kind| {
        let machine = (kind == MailKind::Unknown).then_some(IconName::Mail);
        sender_symbol(kind).or(machine)
    });
    let Some(symbol) = symbol else {
        return Avatar::new(from.display_name().to_owned(), AVATAR).into_any_element();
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
