//! What the three pages with a choice are made of.

use gpui::{App, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::{Welcome, frame::Page};
use crate::shared::{
    palette::Palette,
    ui::{TypeScale, dp, focus_ring, inner_ring, logo},
};

impl Welcome {
    /// "Skip" and "Next", which after the last step leads to the mail.
    pub(super) fn step_page(&self, content: Div, is_open: bool, step: SetupStep, cx: &App) -> Page {
        let is_last = step == SetupStep::Watch;
        let next = if is_last && self.has_mailboxes(cx) {
            t!("welcome.setup.finish")
        } else {
            t!("welcome.setup.next")
        };
        Page::new(content)
            .out(t!("welcome.setup.later").into_owned(), |this, _, cx| {
                this.skip(cx)
            })
            .next(next.into_owned(), is_open)
    }

    /// One answer with its reason. The keyboard reaches it with the arrows.
    pub(super) fn option(
        &self,
        index: usize,
        [title, more]: [String; 2],
        is_chosen: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let (edge, ring) = if is_chosen {
            (palette.accent, inner_ring(palette.accent))
        } else {
            (palette.border_strong, Vec::new())
        };
        let dot = div()
            .size(dp(18.))
            .mt(dp(1.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border(px(1.5))
            .border_color(if is_chosen {
                palette.accent
            } else {
                palette.bar
            })
            .children(is_chosen.then(|| div().size(dp(9.)).rounded_full().bg(palette.accent)));
        div()
            .id(("answer", index))
            .role(gpui::Role::RadioButton)
            .aria_label(SharedString::from(format!("{title}. {more}")))
            .aria_selected(is_chosen)
            .when_some(self.stops.get(index), |this, stop| this.track_focus(stop))
            .px(dp(16.))
            .py(dp(14.))
            .flex()
            .items_center()
            .gap(dp(14.))
            .rounded(px(10.))
            .border_1()
            .border_color(edge)
            .bg(palette.surface)
            .shadow(ring)
            .when(!is_chosen, |this| {
                this.hover(|style| style.bg(palette.hover))
            })
            .focus_visible(|style| style.shadow(focus_ring(palette.accent, palette.surface)))
            .child(
                div()
                    .flex_1()
                    .min_w(dp(200.))
                    .flex()
                    .gap(dp(14.))
                    .child(dot)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(div().text_color(palette.muted).child(more)),
                    ),
            )
    }
}

pub fn list(answers: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div()
        .mt(dp(24.))
        .flex()
        .flex_col()
        .gap(dp(8.))
        .children(answers)
}

/// How an alert would look on the desktop.
pub fn sample(is_hidden: bool, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let title = if is_hidden {
        t!("welcome.alerts.hide_toast")
    } else {
        t!("welcome.alerts.full_toast")
    };
    let from = (!is_hidden).then(|| t!("welcome.opening.sample.school.who").into_owned());
    div()
        .w(dp(236.))
        .flex_none()
        .px(dp(12.))
        .py(dp(9.))
        .flex()
        .items_center()
        .gap(dp(10.))
        .rounded(px(8.))
        .bg(palette.raised)
        .border_1()
        .border_color(palette.border)
        .type_note()
        .child(logo(cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into_owned()),
                )
                .children(from.map(|from| div().text_color(palette.muted).child(from))),
        )
}
