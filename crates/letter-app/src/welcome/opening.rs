//! The first picture: what Letter does, told by one heap of mail. The words and
//! the buttons work from the first frame; only the scene behind them moves.

use std::time::Instant;

use gpui::{
    AnyElement, BoxShadow, Context, Div, Hsla, StyleRefinement, Window, div, point, prelude::*, px,
};
use rust_i18n::t;

use super::{
    Welcome,
    frame::size,
    opening_sheet::sheet,
    scene::{END, Place},
};
use crate::{
    session::{Layer, Session},
    shared::{
        figures::Level,
        palette::{Palette, mix},
        ui::{Button, IconName, TypeScale, dp, icon},
    },
};

/// Places on the page, by the size of the window.
pub struct Measures {
    pub width: f32,
    pub height: f32,
    pub is_narrow: bool,
    pub is_low: bool,
    pub left: f32,
    pub sheet: (f32, f32),
    pub head: f32,
    pub row: f32,
}

impl Measures {
    fn of((width, height): (f32, f32)) -> Self {
        let is_low = height < 640.;
        let (left, sheet) = if width < 960. {
            (28., 0.715)
        } else if width < 1100. {
            (40., 0.61)
        } else {
            ((width * 0.055).round(), 0.59)
        };
        Self {
            width,
            height,
            is_narrow: width < 1100.,
            is_low,
            left,
            sheet: (
                (width * sheet).round(),
                (height * 0.105).clamp(52., 96.).round(),
            ),
            head: if is_low { 48. } else { 64. },
            row: if is_low { 34. } else { 44. },
        }
    }

    fn wordmark(&self) -> f32 {
        if self.is_narrow {
            252.
        } else if self.width > 1380. {
            356.
        } else {
            316.
        }
    }

    fn place(&self) -> Place {
        let aside = if self.width < 960. {
            112.
        } else if self.is_narrow {
            22.
        } else if self.width < 1380. {
            34.
        } else {
            6.
        };
        let scale = (self.width / 1240.)
            .min(self.height / 760.)
            .clamp(0.74, 1.3);
        let (x, y) = self.sheet;
        let line = |line: usize| {
            let middle = self.head + self.row * (line as f32 + 0.5);
            (x + 6., y + middle)
        };
        Place {
            center: self.width / 2. + aside,
            scale,
            foot: 104.,
            flags: Some((std::array::from_fn(line), 34.)),
        }
    }
}

impl Welcome {
    /// The moment to draw. It asks for the next frame only while something
    /// moves.
    fn moment(&mut self, window: &Window, cx: &mut Context<Self>) -> f32 {
        let now = Instant::now();
        let place = size(window);
        let is_resized = self.opened_at.replace(place).is_some_and(|it| it != place);
        if self.session.read(cx).welcome.plays && !self.intro.is_playing() {
            if self.intro.waits(now, window.is_window_active()) && !Level::is_forced() {
                window.request_animation_frame();
                return 0.;
            }
            if Level::of(window, cx) == Level::Full {
                self.intro.begin(now);
            } else {
                self.intro_is_over(cx);
            }
        }
        if !self.intro.is_playing() {
            return END;
        }
        let is_looked_at = window.is_window_active() && !is_resized;
        match self.intro.moment(now, Level::is_forced()) {
            Some(ms) if is_looked_at || Level::is_forced() && !is_resized => {
                window.request_animation_frame();
                ms
            }
            _ => {
                self.intro_is_over(cx);
                END
            }
        }
    }

    /// Any key, any click, a new size: the last picture stands in the next
    /// frame.
    pub(super) fn end_intro(&mut self, cx: &mut Context<Self>) {
        let is_waiting = self.session.read(cx).welcome.plays;
        if self.intro.is_playing() || is_waiting && self.shown == Some(Layer::Opening) {
            self.intro_is_over(cx);
            cx.notify();
        }
    }

    fn intro_is_over(&mut self, cx: &mut Context<Self>) {
        self.intro.end();
        if let Some((pictures, slowest)) = self.scene.read(cx).slowest() {
            tracing::debug!(pictures, ?slowest, "the intro was painted");
        }
        let session = self.session.clone();
        // It may be noticed while a picture is drawn.
        cx.defer(move |cx| session.update(cx, Session::note_intro));
    }

    pub(super) fn set_up(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.intro.is_leaving() {
            return;
        }
        if window.last_input_was_keyboard() || Level::of(window, cx) != Level::Full {
            return self.enter(cx);
        }
        self.intro.leave(Instant::now());
        cx.notify();
    }

    fn enter(&self, cx: &mut Context<Self>) {
        let session = self.session.clone();
        cx.defer(move |cx| {
            session.update(cx, Session::go_on_with_setup);
        });
    }

    pub(super) fn opening(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let measures = Measures::of(size(window));
        let ms = self.moment(window, cx);
        let (words, fall) = match self.intro.leaving(Instant::now()) {
            None => (1., 0.),
            Some(Some(leaving)) => {
                window.request_animation_frame();
                leaving
            }
            Some(None) => {
                self.enter(cx);
                (0., 1.)
            }
        };
        let place = measures.place();
        self.scene
            .update(cx, |scene, cx| scene.set(place, ms, fall, cx));
        let scene = StyleRefinement::default().size_full();
        let glow = div()
            .absolute()
            .left(dp(measures.width * 0.66))
            .top(dp(measures.height * 0.36))
            .size(px(10.))
            .rounded_full()
            .bg(palette.compose)
            .opacity(0.2)
            .shadow(vec![shadow(palette.compose, 0., 220., 230.)]);
        div()
            .id("opening")
            .size_full()
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| this.end_intro(cx)))
            .child(glow)
            .child(sheet(&measures, ms, words, &palette))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(self.scene.clone().cached(scene)),
            )
            .child(self.hero(&measures, cx).opacity(words))
            .into_any_element()
    }

    fn hero(&self, measures: &Measures, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let gap = |usual: f32, low: f32| dp(if measures.is_low { low } else { usual });
        let mark = measures.wordmark();
        let height = mark * 92. / 304.;
        let layer = |name, color| {
            icon(name, dp(mark), color)
                .absolute()
                .top_0()
                .left_0()
                .w(dp(mark))
                .h(dp(height))
        };
        let wordmark = div()
            .id("wordmark")
            .role(gpui::Role::Heading)
            .aria_label("Letter")
            .relative()
            .ml(dp(-4.))
            .w(dp(mark))
            .h(dp(height))
            .child(layer(
                IconName::WordmarkSide,
                mix(palette.desk_muted, palette.desk, 0.45),
            ))
            .child(layer(IconName::WordmarkFace, palette.desk_text));
        let widest = if measures.width < 960. {
            345.
        } else if measures.is_narrow {
            300.
        } else {
            400.
        };
        let start = Button::new("start", t!("welcome.opening.start"))
            .primary()
            .large()
            .on_desk()
            .focus(&self.primary)
            .on_click(cx.listener(|this, _, window, cx| this.set_up(window, cx)));
        let look = Button::new("look", t!("welcome.opening.look"))
            .large()
            .on_desk()
            .quiet()
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::start_example);
            }));
        div()
            .absolute()
            .left(dp(measures.left))
            .top(dp((measures.height * 0.13).clamp(56., 128.)))
            .w(dp(if measures.is_narrow { 380. } else { 430. }))
            .text_color(palette.desk_text)
            .child(wordmark)
            .child(
                div()
                    .mt(gap(20., 12.))
                    .max_w(dp(340.))
                    .type_title()
                    .child(t!("welcome.opening.promise").into_owned()),
            )
            .child(
                div()
                    .mt(dp(8.))
                    .max_w(dp(340.))
                    .text_color(palette.desk_muted)
                    .child(t!("welcome.opening.more").into_owned()),
            )
            .child(
                div()
                    .mt(gap(28., 16.))
                    .max_w(dp(widest))
                    .flex()
                    .flex_wrap()
                    .gap(dp(8.))
                    .child(start)
                    .child(look),
            )
            .child(self.opening_choices(cx).mt(gap(20., 12.)))
    }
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
