//! The example of the page Now beside the words of the first picture.

use gpui::{BoxShadow, Div, FontWeight, Hsla, div, ease_out_quint, point, prelude::*, px};
use rust_i18n::t;

use super::{
    opening::Measures,
    scene::{END, ROW, SHEET, arrival, part},
};
use crate::shared::{
    due::Urgency,
    palette::{Palette, mix},
    ui::{Pennant, TypeScale, dp},
};

/// The flags of the example and their lengths.
const FLAGS: [(Urgency, f32); 3] = [
    (Urgency::Hours, 112.),
    (Urgency::Days, 104.),
    (Urgency::Days, 80.),
];

/// Three lines as they stand on Now. It runs out of the window at the right.
pub fn sheet(measures: &Measures, ms: f32, words: f32, palette: &Palette) -> Div {
    let (left, top) = measures.sheet;
    let shown = part(ms, SHEET.0, SHEET.0 + 240.) * words;
    let slide = (1. - ease_out_quint()(part(ms, SHEET.0, SHEET.1))) * 56.;
    let is_dark = palette.surface.l < 0.5;
    let side = if is_dark {
        mix(palette.surface, palette.desk_muted, 0.28)
    } else {
        mix(palette.desk_muted, palette.desk, 0.45)
    };
    let soft = palette.shadow.opacity(0.6);
    let pad = if measures.is_low { 10. } else { 16. };
    let rows = (0..3).map(|line| sheet_row(line, measures, ms, palette));
    div()
        .absolute()
        .left(dp(left + slide))
        .top(dp(top))
        .w(dp(measures.width - left + 24.))
        .opacity(shown)
        .rounded(px(10.))
        .bg(palette.surface)
        .shadow(vec![shadow(soft, 34., 60., -8.), shadow(side, 6., 0., 0.)])
        .child(
            div()
                .h(dp(measures.head))
                .px(dp(24.))
                .pt(dp(if measures.is_low { 13. } else { 22. }))
                .type_heading()
                .truncate()
                .child(t!("welcome.opening.sample.title").into_owned()),
        )
        .children(rows)
        .child(
            div()
                .px(dp(24.))
                .py(dp(pad))
                .truncate()
                .text_color(palette.muted)
                .opacity(part(ms, END - ROW, END))
                .child(t!("welcome.opening.sample.rest", count = 214).into_owned()),
        )
}

fn sheet_row(line: usize, measures: &Measures, ms: f32, palette: &Palette) -> Div {
    let (urgency, length) = FLAGS[line];
    let key = ["school", "bank", "friend"][line];
    let word = |part: &str| t!(format!("welcome.opening.sample.{key}.{part}")).into_owned();
    let at = arrival(line);
    let (column, who, gap) = if measures.is_narrow {
        (118., 126., 10.)
    } else {
        (124., 152., 20.)
    };
    let shown = part(ms, at, at + ROW);
    div()
        .h(dp(measures.row))
        .pr(dp(40.))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .border_b_1()
        .border_color(palette.border)
        .child(
            div().w(dp(column)).flex_none().flex().child(
                Pennant::new(urgency, word("flag"), 34.)
                    .at_least(length)
                    .unrolled(part(ms, at - 60., at + ROW)),
            ),
        )
        .child(
            div()
                .w(dp(who))
                .ml(dp(gap))
                .pr(dp(12.))
                .flex_none()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .opacity(shown)
                .child(word("who")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .opacity(shown)
                .child(word("what")),
        )
}

pub fn shadow(color: Hsla, down: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(down)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}
