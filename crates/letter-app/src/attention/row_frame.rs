//! What all rows of Now, Unclear and Later have in common.

use gpui::{App, Div, ElementId, Stateful, Window, div, prelude::*};

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{TypeScale, dp, inner_ring},
    },
};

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
