use gpui::{
    AnimationExt, App, ElementId, IntoElement, Length, RenderOnce, SharedString, SpringPlayback,
    Window, div, prelude::*, relative,
};

use super::measure::dp;
use crate::shared::{motion::quick, palette::Palette};

/// A step below it is drawn with the next picture and asks for none itself.
const VISIBLE: f32 = 0.01;

/// How far work is whose end is known. It moves only when a number arrives.
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    words: SharedString,
    done: u64,
    total: u64,
    width: Length,
    is_on_desk: bool,
    is_edge: bool,
}

impl ProgressBar {
    /// `id` belongs to the work and not to its place in a list: another work
    /// must not go on from where this one stood. A `total` of 0 is not known
    /// yet.
    pub fn new(
        id: impl Into<ElementId>,
        words: impl Into<SharedString>,
        done: u64,
        total: u64,
    ) -> Self {
        Self {
            id: id.into(),
            words: words.into(),
            done,
            total,
            width: relative(1.).into(),
            is_on_desk: false,
            is_edge: false,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// On the desk around the sheet.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }

    /// Takes the place of a dividing line.
    pub fn edge(mut self) -> Self {
        self.is_edge = true;
        self
    }

    fn share(&self) -> f32 {
        if self.total == 0 {
            return 0.;
        }
        (self.done as f64 / self.total as f64).min(1.) as f32
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (fill, track) = if self.is_on_desk {
            (palette.desk_text, palette.desk_line)
        } else {
            (palette.ink, palette.border)
        };
        let (height, radius) = if self.is_edge { (2., 0.) } else { (4., 2.) };
        let share = self.share();
        let before = window.use_keyed_state(self.id.clone(), cx, |_, _| share);
        let falls = before.update(cx, |before, _| std::mem::replace(before, share)) > share;
        let mut spring = quick(share, window).with_epsilon(VISIBLE);
        if falls {
            spring = spring.playback(SpringPlayback::Completed);
        }
        let fill = div().h_full().rounded(dp(radius)).bg(fill).with_spring(
            "fill",
            spring,
            |fill, share| fill.w(relative(share.clamp(0., 1.))),
        );
        div()
            .id(self.id)
            .debug_selector(|| "progress-bar".into())
            .role(gpui::Role::ProgressIndicator)
            .aria_label(self.words)
            .when(self.total > 0, |bar| {
                bar.aria_min_numeric_value(0.)
                    .aria_max_numeric_value(100.)
                    .aria_numeric_value(f64::from((share * 100.).round()))
            })
            .w(self.width)
            .h(dp(height))
            .flex_none()
            .rounded(dp(radius))
            .bg(track)
            .child(fill)
    }
}

#[cfg(test)]
mod tests {
    use std::{path::Path, time::Duration};

    use gpui::{Context, TestAppContext};
    use letter_settings::ThemeCatalog;

    use super::*;

    struct Job {
        done: u64,
    }

    impl Render for Job {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(gpui::px(400.))
                .child(ProgressBar::new("job", "Archive", self.done, 1000))
        }
    }

    #[gpui::test]
    fn a_small_step_asks_for_no_picture_and_a_step_back_jumps(cx: &mut TestAppContext) {
        let themes = ThemeCatalog::load(Path::new("none"));
        let palette = themes.all().first().map(Palette::from);
        cx.update(|cx| cx.set_global(palette.expect("a theme")));
        let (job, cx) = cx.add_window_view(|_, _| Job { done: 500 });
        let mut frames_after = |done| {
            job.update(cx, |job, cx| {
                job.done = done;
                cx.notify();
            });
            cx.run_until_parked();
            let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
            for _ in 0..40 {
                cx.executor().advance_clock(Duration::from_millis(16));
                cx.update(|window, cx| window.simulate_next_frame(cx));
                cx.run_until_parked();
            }
            let rest = cx.update(|window, cx| window.simulate_next_frame(cx));
            (frames, rest)
        };
        assert_eq!(frames_after(509), (0, 0));
        let (moving, rest) = frames_after(700);
        assert!(moving > 0);
        assert_eq!(rest, 0);
        assert_eq!(frames_after(200), (0, 0));
    }
}
