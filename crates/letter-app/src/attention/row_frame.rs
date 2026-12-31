//! What all rows of Now, Unclear and Later have in common.

use gpui::{App, Div, ElementId, Stateful, Window, div, prelude::*};

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{TypeScale, dp, inner_ring},
    },
};

/// How strong a row stays that somebody else settled while it was in sight.
pub const SETTLED: f32 = 0.5;

/// Columns of Now, measured from the left edge of the sheet.
#[derive(Debug, Clone, Copy)]
pub struct Columns {
    pub who: f32,
    pub what: f32,
}

impl Columns {
    pub fn of(session: &Session) -> Self {
        if session.is_cramped {
            Self {
                who: 146.,
                what: 290.,
            }
        } else {
            Self {
                who: 160.,
                what: 330.,
            }
        }
    }
}

/// The ground of every row on Now and Later.
pub fn row_frame(
    id: ElementId,
    height: f32,
    is_focused: bool,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let palette = Palette::of(cx);
    div()
        .id(id)
        .role(gpui::Role::ListItem)
        .aria_selected(is_focused)
        .relative()
        .w_full()
        .h(dp(height))
        .pr(dp(24.))
        .flex()
        .items_center()
        .type_body()
        .border_b_1()
        .border_color(palette.border)
        .hover(|style| style.bg(palette.hover))
        .when(is_focused, |row| {
            row.bg(palette.hover)
                .when(window.last_input_was_keyboard(), |row| {
                    row.shadow(inner_ring(palette.accent))
                })
        })
}

/// Facts beside a title or below it. The second one stands there only when it
/// fits whole: it would wrap, and the next line is not shown.
pub fn reasons_beside(reasons: Vec<String>, cx: &App) -> Div {
    let mut reasons = reasons.into_iter();
    let first = reasons.next().unwrap_or_default();
    div()
        .flex_1()
        .min_w_0()
        .h(dp(20.))
        .overflow_hidden()
        .flex()
        .flex_wrap()
        .text_color(Palette::of(cx).muted)
        .child(div().max_w_full().truncate().child(first))
        .children(reasons.map(|words| {
            let words = format!("\u{a0}· {words}");
            div().flex_none().whitespace_nowrap().child(words)
        }))
}
