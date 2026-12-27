use gpui::{AnyElement, ClipboardItem, Context, FontWeight, div, prelude::*, px};
use letter_mail::{Message, ReplyText};
use rust_i18n::t;

use super::{Reader, received_files};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    ui::{Avatar, Hover, IconButton, IconName, linked_text},
};

const AVATAR: gpui::Pixels = px(36.);
/// Aligns text with the name beside the avatar.
const TEXT_INDENT: gpui::Pixels = px(48.);

impl Reader {
    /// An earlier message of the thread on one line.
    pub(super) fn folded_message(
        index: usize,
        message: &Message,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let id = ("folded", message.id.0 as u64).into();
        let hover = Hover::new(&id, window, cx);
        let message_id = message.id;
        let text = ReplyText::split(&message.body);
        let preview = text.fresh.lines().find(|line| !line.trim().is_empty());
        hover
            .track(div().id(id))
            .role(gpui::Role::Button)
            .aria_label(t!("mail.expand").into_owned())
            .relative()
            .h(px(48.))
            .flex()
            .items_center()
            .gap_3()
            .when(index > 0, |this| {
                this.border_t_1().border_color(palette.border)
            })
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(|style| style.border_2().border_color(palette.accent))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.unfolded.insert(message_id);
                cx.notify();
            }))
            .child(hover.fill(palette.hover, px(8.)))
            .child(
                div()
                    .w(px(36.))
                    .flex()
                    .flex_none()
                    .justify_center()
                    .child(Avatar::new(
                        message.from.display_name().to_owned(),
                        message.from.email.clone(),
                        px(26.),
                    )),
            )
            .child(
                div()
                    .relative()
                    .flex_none()
                    .child(message.from.display_name().to_owned()),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(palette.muted)
                    .child(preview.unwrap_or_default().to_owned()),
            )
            .child(
                div()
                    .relative()
                    .flex_none()
                    .pr_2()
                    .text_size(px(12.5))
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
                    .pl(TEXT_INDENT)
                    .line_height(gpui::relative(1.55))
                    .child(linked_text(("body", index), text.fresh, cx));
                Some(text)
            }
        };
        div()
            .py_5()
            .flex()
            .flex_col()
            .when(index > 0, |this| {
                this.border_t_1().border_color(palette.border)
            })
            .child(self.message_header(index, message, cx))
            .children(body)
            .children(received_files(message, &self.session, cx).map(|files| files.pl(TEXT_INDENT)))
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
                            .text_size(px(12.5))
                            .text_color(palette.muted)
                            .child(message.from.email.clone()),
                    ),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(palette.muted)
                    .child(t!("mail.to", names = recipients).into_owned()),
            );
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(Avatar::new(
                message.from.display_name().to_owned(),
                message.from.email.clone(),
                AVATAR,
            ))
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
                            .text_size(px(12.5))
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
