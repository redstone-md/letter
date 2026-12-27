use gpui::{App, Entity, FontWeight, Window, div, prelude::*, px};
use letter_mail::Chat;
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Avatar, Hover, count_badge, fill},
    },
};

/// One chat in the list.
#[derive(IntoElement)]
pub struct ChatRow {
    pub session: Entity<Session>,
    pub chat: Chat,
    /// Identifies the chat among all accounts.
    pub key: u64,
    pub is_open: bool,
    pub is_compact: bool,
}

impl ChatRow {
    pub fn height(&self) -> f32 {
        if self.is_compact { 56. } else { 70. }
    }
}

impl RenderOnce for ChatRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let id = ("chat", self.key).into();
        let hover = Hover::new(&id, window, cx);
        let height = self.height();
        let Self {
            session,
            chat,
            is_open,
            is_compact,
            ..
        } = self;
        let preview = if chat.last_is_outgoing {
            t!("chat.you", text = chat.preview).into_owned()
        } else {
            chat.preview.clone()
        };
        let opened = chat.clone();
        hover
            .track(div().id(id))
            .role(gpui::Role::ListItem)
            .aria_label(chat.title.clone())
            .aria_selected(is_open)
            .relative()
            .w_full()
            .h(px(height))
            .px_2()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.open_chat(opened.clone(), cx));
            })
            .child(
                div()
                    .relative()
                    .size_full()
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(hover.fill(palette.hover, px(12.)))
                    .child(fill("open", is_open, palette.selected, px(12.)))
                    .child(Avatar::new(
                        chat.title.clone(),
                        chat.key.clone(),
                        px(if is_compact { 36. } else { 46. }),
                    ))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(chat.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(12.))
                                            .text_color(palette.muted)
                                            .child(DateLabel::new(chat.last_at).short()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(13.))
                                            .text_color(palette.muted)
                                            .child(preview),
                                    )
                                    .children(count_badge(chat.unread, cx)),
                            ),
                    ),
            )
    }
}
