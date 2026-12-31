//! The column beside the pages: the steps, and what is connected.

use gpui::{App, Context, Div, FontWeight, SharedString, StyleRefinement, div, prelude::*, px};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::Welcome;
use crate::{
    accounts::account_stamp,
    session::{Layer, Session},
    shared::{
        palette::Palette,
        ui::{IconName, TallStamp, Tooltip, TypeScale, dp, icon, logo},
    },
};

/// More stamps would cover the heap.
const STAMPS: usize = 24;

impl Welcome {
    pub(super) fn side(&self, step: SetupStep, width: f32, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let steps = session.setup_steps(step);
        let steps = steps
            .into_iter()
            .map(|it| step_row(it, it == step, it < step, cx));
        let connected = session.accounts.iter();
        let connected: Vec<_> = connected
            .filter(|it| !session.lacks_sign_in(&it.id))
            .collect();
        let count = connected.len();
        let stamps = connected.into_iter().take(STAMPS).map(|account| {
            let stamp = &account.stamp;
            let letters = account_stamp(session, &account.id, 30.).map(|it| it.letters());
            div()
                .id(SharedString::from(format!("stamp {}", account.address)))
                .tooltip(Tooltip::of(account.address.clone(), None))
                .child(
                    TallStamp::new(letters.unwrap_or_default(), stamp.color(), 30., 36.).on_desk(),
                )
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
