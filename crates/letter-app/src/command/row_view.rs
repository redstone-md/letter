//! One line below the command field.

use gpui::{App, Div, FontWeight, Stateful, div, prelude::*, px};
use rust_i18n::t;

use super::{
    field_view::save_key,
    rows::{Item, Target},
};
use crate::{
    accounts::account_stamp,
    session::Session,
    shared::{
        palette::Palette,
        ui::{TypeScale, dp, icon},
    },
};

pub fn head_line(name: &str, cx: &App) -> Div {
    div()
        .flex_none()
        .px(dp(10.))
        .pt(dp(10.))
        .pb(dp(4.))
        .type_note()
        .font_weight(FontWeight::MEDIUM)
        .text_color(Palette::of(cx).muted)
        .child(t!(name).into_owned())
}

/// `key` is the shortcut of a command.
pub fn item_line(
    index: usize,
    item: &Item,
    key: Option<String>,
    session: &Session,
    is_current: bool,
    cx: &App,
) -> Stateful<Div> {
    let palette = Palette::of(cx);
    let is_off = item.hindrance.is_some();
    let color = if is_off { palette.muted } else { palette.text };
    let account = item.account.as_ref();
    let stamp = account.and_then(|id| account_stamp(session, id, 20.));
    let hint = hint(item, is_current);
    let quiet = |text: String| {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_color(palette.muted)
            .child(text)
    };
    div()
        .id(("line", index))
        .role(gpui::Role::ListItem)
        .aria_label(format!("{} {}", item.title, item.note))
        .aria_selected(is_current)
        .h(dp(34.))
        .px(dp(10.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(10.))
        .rounded(px(7.))
        .text_color(color)
        .when(is_current, |line| line.bg(palette.selected))
        .when(!is_current && !is_off, |line| {
            line.hover(|style| style.bg(palette.hover))
        })
        .child(icon(item.symbol, dp(16.), palette.muted))
        .child(
            div()
                .min_w_0()
                .flex_shrink_1()
                .truncate()
                .when(item.is_unread, |title| {
                    title.font_weight(FontWeight::SEMIBOLD)
                })
                .child(item.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w(dp(80.))
                .truncate()
                .text_color(palette.muted)
                .child(item.note.clone()),
        )
        .children(hint.map(|hint| quiet(hint).type_note()))
        .children(stamp)
        .children((!item.end.is_empty()).then(|| quiet(item.end.clone())))
        .children(key.map(|key| quiet(key).type_note()))
}

/// Why it is grey, or what else can be done with it.
fn hint(item: &Item, is_current: bool) -> Option<String> {
    if let Some(reason) = item.hindrance {
        return Some(t!(reason).into_owned());
    }
    match item.target {
        Target::File {
            is_proven: true, ..
        } if is_current => Some(t!("command.open_file", key = save_key()).into_owned()),
        Target::File {
            is_proven: false, ..
        } => Some(t!("command.open_mail").into_owned()),
        _ => None,
    }
}
