//! What stays around every page of the setting up: the steps and the heap at
//! the left, the buttons below.

use gpui::{AnyElement, App, Context, Div, SharedString, Window, div, prelude::*, px};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::Welcome;
use crate::{
    session::Layer,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, Working, dp},
    },
    workspace::{TITLE_BAR, sheet_corners},
};

const RADIUS: gpui::Pixels = px(10.);

pub type Act = fn(&mut Welcome, &mut Window, &mut Context<Welcome>);

/// One page: what it asks, and its buttons.
pub struct Page {
    pub content: Div,
    pub is_wide: bool,
    /// The quiet ways out and their words.
    pub out: Vec<(SharedString, Act)>,
    /// The main button. `None` where the page has it itself.
    pub next: Option<(SharedString, bool)>,
}

impl Page {
    pub fn new(content: Div) -> Self {
        Self {
            content,
            is_wide: false,
            out: Vec::new(),
            next: None,
        }
    }

    pub fn wide(mut self) -> Self {
        self.is_wide = true;
        self
    }

    pub fn out(mut self, words: impl Into<SharedString>, act: Act) -> Self {
        self.out.push((words.into(), act));
        self
    }

    pub fn next(mut self, words: impl Into<SharedString>, is_open: bool) -> Self {
        self.next = Some((words.into(), is_open));
        self
    }
}

/// The question of a page and what to know about it.
pub fn heading(title: impl Into<SharedString>, hint: Option<String>, cx: &App) -> Div {
    let muted = Palette::of(cx).muted;
    div()
        .child(div().type_title().child(title.into()))
        .children(hint.map(|hint| {
            div()
                .mt(dp(8.))
                .max_w(dp(560.))
                .text_color(muted)
                .child(hint)
        }))
}

/// A heading with the sign of what it speaks of.
pub fn busy_heading(heading: Div, words: impl Into<SharedString>) -> Div {
    let sign = Working::new("heading-works", words)
        .silent_words()
        .patient();
    heading
        .relative()
        .child(div().absolute().top(dp(8.)).right_0().child(sign))
}

/// Width and height of the window at the usual text size.
pub fn size(window: &Window) -> (f32, f32) {
    let size = window.viewport_size();
    let unit = window.rem_size() / 16.;
    (size.width / unit, size.height / unit)
}

impl Welcome {
    pub(super) fn frame(
        &mut self,
        step: SetupStep,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let (width, height) = size(window);
        let air = ((height - 600.) * 0.24).clamp(24., 88.);
        let widest = if page.is_wide { 912. } else { 632. };
        let content = div()
            .id("setup-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .items_center()
            .child(
                page.content
                    .w_full()
                    .max_w(dp(widest + 48.))
                    .flex_none()
                    .px(dp(24.))
                    .pt(dp(air))
                    .pb(dp(24.)),
            );
        let content = div().size_full().flex().flex_col().child(content);
        let number = self.page_number(Layer::Setup(step));
        let content = self.entrance.show(content, number, window);
        let footer = self.footer(page.out, page.next, cx);
        div()
            .size_full()
            .flex()
            .child(self.side(step, if width < 1100. { 232. } else { 264. }, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pt(dp(TITLE_BAR))
                    .pr(dp(8.))
                    .pb(dp(8.))
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .overflow_hidden()
                            .rounded(RADIUS)
                            .bg(palette.surface)
                            .flex()
                            .flex_col()
                            .child(div().flex_1().min_h_0().child(content))
                            .child(footer)
                            .child(sheet_corners(RADIUS, palette.desk_end)),
                    ),
            )
            .into_any_element()
    }

    fn footer(
        &self,
        out: Vec<(SharedString, Act)>,
        next: Option<(SharedString, bool)>,
        cx: &Context<Self>,
    ) -> Div {
        let palette = Palette::of(cx);
        let back = Button::new("back", t!("welcome.setup.back"))
            .icon(IconName::ArrowLeft)
            .large()
            .quiet()
            .on_click(cx.listener(|this, _, window, cx| this.leave_page(window, cx)));
        div()
            .h(dp(64.))
            .flex_none()
            .px(dp(24.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .border_t_1()
            .border_color(palette.border)
            .bg(palette.raised)
            .rounded_b(RADIUS)
            .child(back)
            .child(div().flex_1())
            .children(
                out.into_iter()
                    .rev()
                    .enumerate()
                    .map(|(index, (words, act))| {
                        Button::new(("out", index), words)
                            .large()
                            .quiet()
                            .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
                    }),
            )
            .children(next.map(|(words, is_open)| {
                Button::new("next", words)
                    .primary()
                    .large()
                    .disabled(!is_open)
                    .focus(&self.primary)
                    .on_click(cx.listener(|this, _, window, cx| this.proceed(window, cx)))
            }))
    }

    /// The button "Back" leaves the page even while an answer is on it.
    fn leave_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shows_steps = true;
        self.go_back(window, cx);
    }
}
