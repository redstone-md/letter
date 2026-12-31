//! A question above the page: a dimmed window and a sheet in its middle.

use gpui::{AnimationExt, AnyElement, App, Div, Entity, Pixels, Window, div, prelude::*, px};

use crate::{
    session::Session,
    shared::{
        motion::quick,
        palette::Palette,
        ui::{dp, float_shadow},
    },
    welcome::tour::{Target, target},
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
    cx: &App,
) -> AnyElement {
    let asking = session.clone();
    let close = move |_: &mut Window, cx: &mut App| asking.update(cx, Session::stop_asking);
    dialog((label, sheet), is_open, session, close, window, cx)
}

/// The same for a sheet that closes in its own way.
pub fn dialog(
    named: (String, Div),
    is_open: bool,
    session: &Entity<Session>,
    close: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    dialog_of(WIDTH, named, is_open, session, close, window, cx)
}

/// The same for a sheet of another width.
pub fn dialog_of(
    width: f32,
    (label, sheet): (String, Div),
    is_open: bool,
    session: &Entity<Session>,
    close: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let sheet = sheet
        .id("sheet")
        .role(gpui::Role::Dialog)
        .aria_label(label)
        .relative()
        .w(dp(width))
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
        .pl(dp(sidebar_width(session.read(cx)) + 16.))
        .flex()
        .items_center()
        .justify_center()
        .bg(palette.scrim)
        .on_click(move |_, window, cx| close(window, cx))
        .children(target(Target::Cover, cx))
        .child(sheet)
        .with_spring("dim", quick(is_open, window).from(false), |scrim, phase| {
            scrim.opacity(phase.interpolate_clamped(0., 1.))
        })
        .into_any_element()
}
