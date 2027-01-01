//! The chat that was chosen, until its mails were read from the store.

use gpui::{App, Context, Div, FontWeight, div, prelude::*, px};
use letter_mail::Chat;
use rust_i18n::t;

use super::ChatView;
use crate::shared::{
    palette::Palette,
    patience::Sign,
    ui::{Avatar, TypeScale, Working, dp},
};

impl ChatView {
    /// `None` without a wait, and for the moment in which the chat before it
    /// still stands there.
    pub(super) fn opening(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let chat = self.session.read(cx).chat_on_its_way().cloned()?;
        let sign = self.patience.sign(true, cx);
        let page = div().size_full().flex().flex_col().type_body();
        if sign == Sign::None {
            let is_first = self.session.read(cx).mail.open_chat.is_none();
            return is_first.then_some(page);
        }
        let words = t!("groups.reading_mails").into_owned();
        // It was measured within its border.
        let height = self.field_height.get();
        let field = height.map(|height| answer_frame(cx).h(height + px(2.)));
        Some(
            page.debug_selector(|| "chat-opening".into())
                .child(chat_head(&chat, cx))
                .child(
                    div()
                        .flex_1()
                        .p(dp(24.))
                        .child(Working::new("chat-loading", words)),
                )
                .children(field),
        )
    }
}

/// Whose chat it is.
pub(super) fn chat_head(chat: &Chat, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .h(dp(52.))
        .px(dp(24.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(12.))
        .border_b_1()
        .border_color(palette.border)
        .child(Avatar::new(chat.title.clone(), 32.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(chat.title.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .type_note()
                        .text_color(palette.muted)
                        .child(chat.key.clone()),
                ),
        )
}

/// Around the field for an answer.
pub(super) fn answer_frame(cx: &App) -> Div {
    div()
        .flex_none()
        .mx(dp(24.))
        .mb(dp(16.))
        .p(dp(8.))
        .rounded(px(10.))
        .border_1()
        .border_color(Palette::of(cx).bar)
}
