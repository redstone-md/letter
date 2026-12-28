use gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*, px};

use crate::shared::palette::Palette;

/// The mark at the left edge of a mail row. Its shape says as much as its
/// colour: solid waits for the user, broken is not sorted out yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoElement)]
pub enum Edge {
    Waits,
    Unclear,
}

impl RenderOnce for Edge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let strip = div().absolute().left_0().top_0().h_full();
        match self {
            Self::Waits => strip
                .w(px(5.))
                .bg(palette.sun)
                .border_r_1()
                .border_color(palette.sun_edge),
            Self::Unclear => strip
                .w(px(4.))
                .py(px(3.))
                .flex()
                .flex_col()
                .justify_between()
                .children((0..3).map(|_| div().w_full().h(gpui::relative(0.24)).bg(palette.ink))),
        }
    }
}
