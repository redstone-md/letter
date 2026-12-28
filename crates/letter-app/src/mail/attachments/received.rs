use gpui::{App, Div, Entity, FontWeight, SharedString, div, prelude::*, px};
use letter_mail::Message;
use rust_i18n::t;

use super::{icon_for, size_label};
use crate::{
    session::{Session, is_program},
    shared::{
        palette::Palette,
        ui::{Button, IconButton, IconName, icon},
    },
};

/// The files of a message: a click opens one, the arrow saves it.
pub fn received_files(message: &Message, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let palette = Palette::of(cx);
    let is_downloading = session.read(cx).mail.downloading.contains_key(&message.id);
    if message.attachments.is_empty() && !message.state.is_partial() {
        return None;
    }
    let files = (0..message.attachments.len()).map(|index| file(message, index, session, cx));
    let save_all = (message.attachments.len() > 1 && !message.state.is_partial()).then(|| {
        let (session, all) = (session.clone(), message.clone());
        let id = SharedString::from(format!("save-all-{}", message.id.0));
        Button::new(id, t!("attachment.save_all"))
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.save_all_attachments(&all, cx));
            })
    });
    let load_rest = (message.state.is_partial() && !is_downloading).then(|| {
        let (session, partial) = (session.clone(), message.clone());
        let id = SharedString::from(format!("load-rest-{}", message.id.0));
        Button::new(id, t!("attachment.load_rest"))
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.complete(&partial, cx));
            })
    });
    Some(
        div()
            .pt_3()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(files)
            .children(save_all)
            .children(load_rest)
            .when(is_downloading, |this| {
                this.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(palette.muted)
                        .child(t!("attachment.downloading").into_owned()),
                )
            }),
    )
}

fn file(message: &Message, index: usize, session: &Entity<Session>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let attachment = &message.attachments[index];
    let id = |action| SharedString::from(format!("{action}-{}-{index}", message.id.0));
    let act = |change: fn(&mut Session, &Message, usize, &mut gpui::Context<Session>)| {
        let (session, message) = (session.clone(), message.clone());
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            session.update(cx, |session, cx| change(session, &message, index, cx));
        }
    };
    // Of a message known in part, the size is not known either.
    let size = (!message.state.is_partial()).then(|| size_label(attachment.size));
    let (name, color) = if is_program(&attachment.name) {
        (IconName::Alert, palette.signal)
    } else {
        (icon_for(&attachment.name), palette.accent)
    };
    div()
        .max_w_full()
        .h(px(38.))
        .pr_1()
        .flex()
        .items_center()
        .rounded(px(9.))
        .border_1()
        .border_color(palette.border)
        .bg(palette.surface)
        .text_size(px(13.))
        .child(
            div()
                .id(id("open"))
                .role(gpui::Role::Button)
                .aria_label(t!("attachment.open", name = attachment.name).into_owned())
                .h_full()
                .min_w_0()
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(8.))
                .cursor_pointer()
                .tab_index(0)
                .hover(|style| style.bg(palette.hover))
                .focus_visible(|style| style.border_2().border_color(palette.accent))
                .on_click(act(Session::open_attachment))
                .child(icon(name, px(17.), color))
                .child(
                    div()
                        .min_w_0()
                        .max_w(px(260.))
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(attachment.name.clone()),
                )
                .children(size.map(|size| {
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(palette.muted)
                        .child(size)
                })),
        )
        .child(
            IconButton::new(id("save"), IconName::Download, t!("attachment.save"))
                .small()
                .on_click(act(Session::save_attachment)),
        )
}
