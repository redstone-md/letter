use gpui::{AnyElement, App, Entity, FontWeight, div, prelude::*, px};
use letter_mail::Chat;
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Avatar, count_badge},
    },
};

pub fn chat_row(
    entity: &Entity<Session>,
    session: &Session,
    index: usize,
    chat: &Chat,
    compact: bool,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let selected = session
        .open_chat
        .as_ref()
        .is_some_and(|open| open.chat.key == chat.key && open.chat.account == chat.account);
    let preview = if chat.last_is_outgoing {
        t!("chat.you", text = chat.preview).into_owned()
    } else {
        chat.preview.clone()
    };
    let (entity, opened) = (entity.clone(), chat.clone());
    div()
        .id(("chat", index))
        .role(gpui::Role::ListItem)
        .aria_label(chat.title.clone())
        .aria_selected(selected)
        .w_full()
        .h(px(if compact { 56. } else { 70. }))
        .px_3()
        .flex()
        .items_center()
        .gap_3()
        .cursor_pointer()
        .when(selected, |this| this.bg(palette.selected))
        .when(!selected, |this| {
            this.hover(|style| style.bg(palette.hover))
        })
        .on_click(move |_, _, cx| {
            entity.update(cx, |session, cx| session.open_chat(opened.clone(), cx));
        })
        .child(Avatar::new(
            chat.title.clone(),
            chat.key.clone(),
            px(if compact { 36. } else { 46. }),
        ))
        .child(
            div()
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
        )
        .into_any_element()
}
