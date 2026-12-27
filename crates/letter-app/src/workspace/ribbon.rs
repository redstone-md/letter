use std::time::Duration;

use gpui::{Animation, AnimationExt, App, Div, div, prelude::*, px};

use crate::shared::palette::Palette;

pub const HEIGHT: f32 = 3.;
const STRIPE: f32 = 14.;
const STRIPES: usize = 24;
/// Red, white, blue, white.
const PERIOD: usize = 4;

/// The edge of an airmail envelope. It runs while mail is on its way.
pub fn ribbon(is_running: bool, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let stripes = || {
        div()
            .absolute()
            .top_0()
            .h_full()
            .flex()
            .children((0..STRIPES).map(|index| {
                let color = match index % PERIOD {
                    0 => palette.signal,
                    2 => palette.accent,
                    _ => palette.sidebar_text,
                };
                div().w(px(STRIPE)).h_full().flex_none().bg(color)
            }))
    };
    div()
        .relative()
        .w_full()
        .h(px(HEIGHT))
        .flex_none()
        .overflow_hidden()
        .when(is_running, |this| {
            this.child(stripes().with_animation(
                "ribbon",
                Animation::new(Duration::from_millis(1100)).repeat(),
                |stripes, progress| stripes.left(px((progress - 1.) * STRIPE * PERIOD as f32)),
            ))
        })
}
