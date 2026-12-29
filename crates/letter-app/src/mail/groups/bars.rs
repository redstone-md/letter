//! Seven bars, one for each day of the last week.

use gpui::{Div, Hsla, div, prelude::*, px};

use crate::shared::ui::dp;

const HEIGHT: f32 = 20.;

/// Days without mail show their place only. `days` ends with today.
pub fn week(days: &[u32], color: Hsla, empty: Hsla) -> Div {
    let most = days.iter().copied().max().unwrap_or_default().max(1);
    div()
        .h(dp(HEIGHT))
        .flex()
        .flex_none()
        .items_end()
        .gap(px(3.))
        .children(days.iter().map(|count| {
            let share = *count as f32 / most as f32;
            let bar = div().w(dp(6.));
            if *count == 0 {
                bar.h(px(1.)).bg(empty)
            } else {
                // One mail beside a thousand is still seen.
                bar.h(dp((HEIGHT * share).max(3.))).bg(color)
            }
        }))
}
