use gpui::{AnyElement, ClipboardItem, Context, FontWeight, div, prelude::*};
use letter_mail::{Message, ReplyText};
use rust_i18n::t;

use super::{Reader, received_files};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    ui::{Avatar, IconButton, IconName, TypeScale, dp, inner_ring, linked_text},
};

const AVATAR: f32 = 32.;
/// Aligns text with the name beside the avatar.
const TEXT_INDENT: f32 = 44.;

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
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let palette = Palette::of(cx);
        // Earlier messages of the thread are above, so quotes only repeat them.
        let letter = self.letter(message, index > 0, cx);
        let body = match letter {
            Some(letter) => Some(div().pt_3().child(letter)),
            // Letters with files often have no text.
            None if message.body.trim().is_empty() => None,
            None => {
                let text = ReplyText::split(&message.body);
                let text = div()
                    .pt_2()
                    .pl(dp(TEXT_INDENT))
                    .type_letter()
                    .child(linked_text(("body", index), text.fresh, cx));
                Some(text)
            }
        };
        div()
            .py(dp(16.))
            .flex()
            .flex_col()
            .when(index > 0, |this| {
                this.border_t_1().border_color(palette.border)
            })
            .child(self.message_header(index, message, cx))
            .children(body)
            .children(
                received_files(message, &self.session, cx).map(|files| files.pl(dp(TEXT_INDENT))),
            )
    }

    fn message_header(&self, index: usize, message: &Message, cx: &Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        let recipients = message
            .recipients
            .iter()
            .map(|person| person.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        let body = message.body.clone();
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
            .child(Avatar::new(message.from.display_name().to_owned(), AVATAR))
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
                    .children(self.version_button(index, message, cx))
                    .child(
                        IconButton::new(("copy", index), IconName::Copy, t!("action.copy"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(body.clone()));
                            }),
                    ),
            )
    }
}
