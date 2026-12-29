//! What the preview shows until it is ready: how much mail there is, and the
//! newest of it.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::{mails::pane, sheet::QuietSheet};
use crate::{
    app::triage::Glance,
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::plural,
        ui::{IconName, TypeScale, dp, empty_state},
    },
};

const ROW: f32 = 44.;

impl QuietSheet {
    pub(super) fn glance(&self, glance: &Glance, is_narrow: bool, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let rows = glance.newest.iter().map(|mail| {
            let subject = match mail.subject.trim() {
                "" => t!("mail.no_subject").into_owned(),
                subject => subject.to_owned(),
            };
            let date = DateLabel::new(mail.sent_at).short();
            let below = format!("{date}, {}", mail.from.display_name());
            div()
                .h(dp(ROW))
                .px(dp(16.))
                .flex()
                .flex_col()
                .flex_none()
                .justify_center()
                .border_b_1()
                .border_color(palette.border)
                .child(div().truncate().child(subject))
                .child(
                    div()
                        .truncate()
                        .type_note()
                        .text_color(palette.muted)
                        .child(below),
                )
        });
        let words = plural("quiet.trying_on", glance.count as u64);
        div()
            .flex()
            .size_full()
            .child(pane(is_narrow, cx).overflow_hidden().children(rows))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(empty_state(IconName::Hourglass, words, cx)),
            )
    }
}
