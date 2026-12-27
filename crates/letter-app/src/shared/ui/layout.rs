use gpui::{App, Div, FontWeight, SharedString, div, prelude::*, px};

use super::icon::{IconName, icon};
use crate::shared::palette::Palette;

/// The number of unread messages; nothing when there are none.
pub fn count_badge(count: u32, cx: &App) -> Option<Div> {
    let palette = Palette::of(cx);
    (count > 0).then(|| {
        div()
            .min_w(px(18.))
            .h(px(18.))
            .px(px(5.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(palette.accent)
            .text_color(palette.on_accent)
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(if count > 99 {
                "99+".to_owned()
            } else {
                count.to_string()
            })
    })
}

pub fn section_title(title: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Palette::of(cx).text)
        .child(title.into())
}

/// Fills an empty pane with what to do next.
pub fn empty_state(name: IconName, title: impl Into<SharedString>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .p_6()
        .text_color(palette.muted)
        .child(icon(name, px(32.), palette.border))
        .child(div().max_w(px(320.)).text_center().child(title.into()))
}
