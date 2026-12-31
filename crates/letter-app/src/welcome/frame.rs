//! What stays around every page of the setting up: the steps and the heap at
//! the left, the buttons below.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, SharedString, StyleRefinement, Window, div,
    prelude::*, px,
};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::Welcome;
use crate::{
    session::{Layer, Session},
    shared::{
        palette::Palette,
        ui::{Button, IconName, TallStamp, Tooltip, TypeScale, dp, icon, logo},
    },
    workspace::{TITLE_BAR, sheet_corners},
};

/// More stamps would cover the heap.
const STAMPS: usize = 24;
const RADIUS: gpui::Pixels = px(10.);

pub type Act = fn(&mut Welcome, &mut Window, &mut Context<Welcome>);

/// One page: what it asks, and its buttons.
pub struct Page {
    pub content: Div,
    pub is_wide: bool,
    /// The quiet way out and its words.
    pub out: Option<(SharedString, Act)>,
    /// The main button. `None` where the page has it itself.
    pub next: Option<(SharedString, bool)>,
}

impl Page {
    pub fn new(content: Div) -> Self {
        Self {
            content,
            is_wide: false,
            out: None,
            next: None,
        }
    }

    pub fn wide(mut self) -> Self {
        self.is_wide = true;
        self
    }

    pub fn out(mut self, words: impl Into<SharedString>, act: Act) -> Self {
        self.out = Some((words.into(), act));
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
        out: Option<(SharedString, Act)>,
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
            .children(out.map(|(words, act)| {
                Button::new("out", words)
                    .large()
                    .quiet()
                    .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
            }))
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

    fn side(&self, step: SetupStep, width: f32, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let steps = session.setup_steps(step);
        let steps = steps
            .into_iter()
            .map(|it| step_row(it, it == step, it < step, cx));
        let count = session.accounts.len();
        let stamps = session.accounts.iter().take(STAMPS).map(|account| {
            let stamp = &account.stamp;
            let letters: String = stamp.short_name().chars().take(4).collect();
            div()
                .id(SharedString::from(format!("stamp {}", account.address)))
                .tooltip(Tooltip::of(account.address.clone(), None))
                .child(TallStamp::new(letters, stamp.color(), 30., 36.).on_desk())
        });
        let connected = (count > 0).then(|| {
            div()
                .px(dp(24.))
                .pt(dp(24.))
                .child(
                    div()
                        .type_note()
                        .text_color(palette.desk_muted)
                        .child(t!("welcome.setup.connected", count = count).into_owned()),
                )
                .child(
                    div()
                        .pt(dp(8.))
                        .flex()
                        .flex_wrap()
                        .gap(dp(6.))
                        .children(stamps),
                )
        });
        let heap = StyleRefinement::default().size_full();
        div()
            .relative()
            .w(dp(width))
            .h_full()
            .flex_none()
            .overflow_hidden()
            .text_color(palette.desk_text)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(self.corner.clone().cached(heap)),
            )
            .child(
                div()
                    .relative()
                    .pt(dp(52.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px(dp(24.))
                            .pb(dp(24.))
                            .flex()
                            .items_center()
                            .gap(dp(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(logo(cx))
                            .child("Letter"),
                    )
                    .children(steps)
                    .children(connected),
            )
    }

    /// What a screen reader says when the layer or its page opens.
    pub(super) fn spoken_title(&self, cx: &App) -> SharedString {
        let session = self.session.read(cx);
        let Some(Layer::Setup(step)) = session.welcome.layer else {
            return format!("Letter. {}", t!("welcome.opening.promise")).into();
        };
        let title = self.title(step, cx);
        format!("{title}. {}", place_of(session, step)).into()
    }
}

/// "Step 1 of 4".
pub fn place_of(session: &Session, step: SetupStep) -> String {
    let steps = session.setup_steps(step);
    let place = steps.iter().position(|it| *it == step).unwrap_or_default() + 1;
    t!("welcome.setup.steps", step = place, steps = steps.len()).into_owned()
}

pub fn step_name(step: SetupStep) -> String {
    match step {
        SetupStep::Mail => t!("welcome.setup.step.mail"),
        SetupStep::Start => t!("welcome.setup.step.start"),
        SetupStep::Alerts => t!("welcome.setup.step.alerts"),
        SetupStep::Watch => t!("welcome.setup.step.watch"),
    }
    .into_owned()
}

fn step_row(step: SetupStep, is_here: bool, is_done: bool, cx: &App) -> impl IntoElement {
    let palette = Palette::of(cx);
    let color = if is_here {
        palette.desk_text
    } else {
        palette.desk_muted
    };
    let dot = div()
        .size(dp(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .map(|dot| {
            if is_done {
                return dot.bg(palette.desk_text.opacity(0.14)).child(icon(
                    IconName::Check,
                    dp(12.),
                    palette.desk_text,
                ));
            }
            let dot = dot.border(px(1.5)).border_color(color);
            dot.when(is_here, |dot| {
                dot.child(div().size(dp(8.)).rounded_full().bg(color))
            })
        });
    let name = step_name(step);
    div()
        .id(SharedString::from(format!("step {name}")))
        .h(dp(36.))
        .px(dp(24.))
        .flex()
        .items_center()
        .gap(dp(12.))
        .text_color(color)
        .when(is_here, |row| row.font_weight(FontWeight::SEMIBOLD))
        .tooltip(Tooltip::of(name.clone(), None))
        .child(dot)
        .child(div().flex_1().min_w_0().truncate().child(name))
}
