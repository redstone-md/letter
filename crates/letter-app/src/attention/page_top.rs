use gpui::{AnyElement, App, Div, Entity, FontWeight, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, icon, inner_ring},
    },
};

/// The head of a page that opened from Now: the way back, what it is, how much.
pub fn page_top(session: &Entity<Session>, title: String, count: Option<String>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .h(dp(62.))
        .px(dp(24.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(16.))
        .border_b_1()
        .border_color(palette.border)
        .type_body()
        .child(way_back(session, cx))
        .child(div().type_title().child(title))
        .children(count.map(|count| div().text_color(palette.muted).child(count)))
}

/// The same with what the page needs beside its title. Without room for all of
/// it in one line, it goes on in a second one, and the title keeps its words.
pub fn wide_top(
    session: &Entity<Session>,
    title: String,
    beside: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Div {
    div()
        .min_h(dp(62.))
        .px(dp(24.))
        .py(dp(12.))
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap_x(dp(16.))
        .gap_y(dp(8.))
        .border_b_1()
        .border_color(Palette::of(cx).border)
        .type_body()
        .child(way_back(session, cx))
        .child(div().flex_none().type_title().child(title))
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(12.))
                .children(beside),
        )
}

/// The way back to Now, before the title of a page that opened from there.
pub fn way_back(session: &Entity<Session>, cx: &App) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let session = session.clone();
    div()
        .id("back")
        .role(gpui::Role::Button)
        .aria_label(t!("view.now").into_owned())
        .h(dp(32.))
        .px(dp(8.))
        .ml(dp(-8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(8.))
        .rounded(px(7.))
        .font_weight(FontWeight::MEDIUM)
        .hover(|style| style.bg(palette.hover))
        .active(|style| style.bg(palette.selected))
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.show(Page::Now, cx));
        })
        .child(icon(IconName::Back, dp(16.), palette.text))
        .child(t!("view.now").into_owned())
}
