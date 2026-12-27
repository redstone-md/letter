use gpui::{AnyElement, App, Entity, FontWeight, SharedString, div, prelude::*, px};
use letter_mail::MessageSummary;
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{IconName, icon},
    },
};

/// One message in the list. An unread one carries the airmail edge.
pub fn message_row(
    entity: &Entity<Session>,
    session: &Session,
    index: usize,
    message: &MessageSummary,
    compact: bool,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let selected = session.selected == Some(message.id);
    let unread = !message.state.seen;
    let weight = if unread {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
    let subject: SharedString = if message.subject.is_empty() {
        t!("mail.no_subject").into_owned().into()
    } else {
        message.subject.clone().into()
    };
    let (entity, id) = (entity.clone(), message.id);
    div()
        .id(("message", index))
        .role(gpui::Role::ListItem)
        .aria_label(format!("{}: {subject}", message.from.display_name()))
        .aria_selected(selected)
        .relative()
        .w_full()
        .h(px(if compact { 52. } else { 76. }))
        .pl_4()
        .pr_3()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(1.))
        .border_b_1()
        .border_color(palette.border.opacity(0.6))
        .cursor_pointer()
        .when(selected, |this| this.bg(palette.selected))
        .when(!selected, |this| {
            this.hover(|style| style.bg(palette.hover))
        })
        .on_click(move |_, _, cx| entity.update(cx, |session, cx| session.open_message(id, cx)))
        .when(unread, |this| this.child(airmail_edge(palette)))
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
                        .font_weight(weight)
                        .child(message.from.display_name().to_owned()),
                )
                .when(message.state.flagged, |this| {
                    this.child(icon(IconName::Star, px(13.), palette.signal))
                })
                .when(message.has_attachments, |this| {
                    this.child(icon(IconName::Paperclip, px(13.), palette.muted))
                })
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(palette.muted)
                        .child(DateLabel::new(message.sent_at).short()),
                ),
        )
        .child(
            div()
                .truncate()
                .text_size(px(13.))
                .font_weight(if unread {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .child(subject),
        )
        .when(!compact, |this| {
            this.child(
                div()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(palette.muted)
                    .child(message.preview.clone()),
            )
        })
        .into_any_element()
}

/// Alternating red and blue, like the border of an airmail envelope.
fn airmail_edge(palette: Palette) -> gpui::Div {
    const STRIPES: usize = 6;
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(px(4.))
        .flex()
        .flex_col()
        .children((0..STRIPES).map(|stripe| {
            div().flex_1().bg(match stripe % 3 {
                0 => palette.signal,
                1 => palette.surface,
                _ => palette.accent,
            })
        }))
}
