//! A question above the page: a dimmed window and a sheet in its middle.

use gpui::{AnimationExt, AnyElement, Div, Entity, Pixels, Window, div, prelude::*, px};

use crate::{
    session::Session,
    shared::{
        motion::quick,
        palette::Palette,
        ui::{dp, float_shadow},
    },
    workspace::sidebar_width,
};

pub const WIDTH: f32 = 560.;

/// Puts a sheet above the window. A click beside it takes the question back.
pub fn frame(
    session: &Entity<Session>,
    label: String,
    sheet: Div,
    is_open: bool,
    window: &Window,
    cx: &gpui::App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let session = session.clone();
    let sheet = sheet
        .id("sheet")
        .role(gpui::Role::Dialog)
        .aria_label(label)
        .relative()
        .w(dp(WIDTH))
        .max_w_full()
        .max_h_full()
        .occlude()
        .overflow_y_scroll()
        .rounded(px(12.))
        .bg(palette.surface)
        .shadow(float_shadow(palette))
        .on_click(|_, _, cx| cx.stop_propagation())
        .with_spring(
            "rise",
            quick(is_open, window).from(false),
            |sheet, phase| {
                let top: Pixels = phase.interpolate(px(12.), px(0.));
                sheet.top(top)
            },
        );
    div()
        .id("sheet-scrim")
        .absolute()
        .inset_0()
        .occlude()
        .p(dp(24.))
        // The middle of the page, not of the window. The page ends 8 before it.
        .pl(dp(sidebar_width(state) + 16.))
        .flex()
        .items_center()
        .justify_center()
        .bg(palette.scrim)
        .on_click(move |_, _, cx| session.update(cx, Session::stop_asking))
        .child(sheet)
        .with_spring("dim", quick(is_open, window).from(false), |scrim, phase| {
            scrim.opacity(phase.interpolate_clamped(0., 1.))
        })
        .into_any_element()
}
