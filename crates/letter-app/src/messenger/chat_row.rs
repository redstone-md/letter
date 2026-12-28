use gpui::{App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_mail::Chat;
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Avatar, TypeScale, dp, inner_ring},
    },
};

/// One chat in the list.
#[derive(IntoElement)]
pub struct ChatRow {
    pub session: Entity<Session>,
    pub chat: Chat,
    pub is_open: bool,
    pub is_compact: bool,
}

impl RenderOnce for ChatRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let Self {
            session,
            chat,
            is_open,
            is_compact,
        } = self;
        let id = SharedString::from(format!("chat {} {}", chat.account.as_str(), chat.key));
        let preview = if chat.last_is_outgoing {
            t!("chat.you", text = chat.preview).into_owned()
        } else {
            chat.preview.clone()
        };
        let is_unread = chat.unread > 0;
        let weight = if is_unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        let title = chat.title.clone();
        let line = || div().flex().items_center().gap(dp(8.));
        let words = div()
            .flex_1()
            .min_w_0()
            .child(
                line()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(weight)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .type_note()
                            .text_color(palette.muted)
                            .child(DateLabel::new(chat.last_at).short()),
                    ),
            )
            .child(
                line()
                    .text_color(palette.muted)
                    .child(div().flex_1().min_w_0().truncate().child(preview))
                    .when(is_unread, |this| {
                        this.child(
                            div()
                                .size(px(7.))
                                .flex_none()
                                .rounded_full()
                                .bg(palette.text),
                        )
                    }),
            );
        div()
            .id(id)
            .role(gpui::Role::ListItem)
            .aria_label(title.clone())
            .aria_selected(is_open)
            .w_full()
            .h(dp(if is_compact { 56. } else { 72. }))
            .px(dp(16.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .type_body()
            .border_b_1()
            .border_color(palette.border)
            .map(|this| {
                if is_open {
                    this.bg(palette.selected)
                } else {
                    this.hover(|style| style.bg(palette.hover))
                }
            })
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.open_chat(chat.clone(), cx));
            })
            .child(Avatar::new(title, 32.))
            .child(words)
    }
}
