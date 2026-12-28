//! The pile of old unread mail on the desk.

use gpui::{
    App, Div, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px, relative,
};

use crate::shared::{
    palette::Palette,
    plural::grouped,
    ui::{TypeScale, dp},
};

/// More marks than these no eye counts.
const MARKS: u64 = 40;

/// Mail that belongs together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackGroup {
    pub label: SharedString,
    pub count: u64,
}

/// Unread mail by group, as long as there is much of it, with a yellow mark for
/// each one that may need the user. It fills the space that it gets.
#[derive(IntoElement)]
pub struct FirstLookStack {
    /// The largest first.
    groups: Vec<StackGroup>,
    found: u64,
    is_started: bool,
}

impl FirstLookStack {
    pub fn new(groups: Vec<StackGroup>, found: u64) -> Self {
        Self {
            groups,
            found,
            is_started: false,
        }
    }

    /// The old mail does not count any more; only the marks stay.
    pub fn started(mut self, is_started: bool) -> Self {
        self.is_started = is_started;
        self
    }

    fn shade(&self, index: usize) -> f32 {
        const SHADES: [f32; 4] = [0.85, 0.65, 0.5, 0.38];
        let shade = SHADES[index.min(SHADES.len() - 1)];
        if self.is_started { shade * 0.2 } else { shade }
    }

    /// As long as their share of all, but never too thin to see.
    fn marks(&self, rest: u64, palette: Palette) -> Div {
        let share = self.found as f32 / (rest + self.found).max(1) as f32;
        let count = self.found.min(MARKS);
        let marks = (0..count).map(|_| {
            div()
                .flex_1()
                .min_w(px(3.))
                .h_full()
                .rounded(px(1.))
                .bg(palette.sun)
        });
        div()
            .h_full()
            .w(relative(share))
            .min_w(px(count as f32 * 6. - 3.))
            .flex()
            .flex_none()
            .gap(px(3.))
            .children(marks)
    }
}

impl RenderOnce for FirstLookStack {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let total = self
            .groups
            .iter()
            .map(|group| group.count)
            .sum::<u64>()
            .max(1);
        let parts = self.groups.iter().enumerate().map(|(index, group)| {
            let share = group.count as f32 / total as f32;
            div()
                .h_full()
                .w(relative(share))
                .min_w(px(2.))
                .rounded(px(2.))
                .bg(palette.desk_text.opacity(self.shade(index)))
        });
        let bar = div()
            .h(dp(48.))
            .flex()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap(px(2.))
                    .overflow_hidden()
                    .children(parts),
            )
            .children((self.found > 0).then(|| self.marks(total, palette)));
        let names = self.groups.iter().enumerate().map(|(index, group)| {
            div()
                .flex()
                .items_center()
                .gap(dp(6.))
                .child(
                    div()
                        .size(dp(8.))
                        .rounded(px(2.))
                        .bg(palette.desk_text.opacity(self.shade(index))),
                )
                .child(group.label.clone())
                .child(
                    div()
                        .text_color(palette.desk_text)
                        .child(grouped(group.count)),
                )
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .gap(dp(12.))
            .overflow_hidden()
            .child(bar)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(dp(20.))
                    .gap_y(dp(4.))
                    .type_note()
                    .text_color(palette.desk_muted)
                    .children(names),
            )
    }
}
