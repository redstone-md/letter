//! Mailboxes of other programs that stay there, each with its reason.

use gpui::{App, Div, FontWeight, div, prelude::*};
use rust_i18n::t;

use super::Welcome;
use crate::{
    accounts::NotTaken,
    shared::{
        palette::Palette,
        ui::{TypeScale, dp},
    },
};

impl Welcome {
    pub(super) fn left_behind(&self, cx: &App) -> Option<Div> {
        let left = self.import.read(cx).not_taken();
        if left.is_empty() {
            return None;
        }
        let palette = Palette::of(cx);
        let rows = left.into_iter().map(|NotTaken { name, reason }| {
            div()
                .min_h(dp(32.))
                .py(dp(5.))
                .flex()
                .flex_wrap()
                .gap_x(dp(12.))
                .child(div().min_w_0().truncate().child(name))
                .child(div().min_w_0().type_note().pt(dp(2.)).child(reason))
        });
        Some(
            div()
                .mt(dp(20.))
                .text_color(palette.muted)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("welcome.found.left_behind").into_owned()),
                )
                .children(rows),
        )
    }
}
