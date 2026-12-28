//! The case in two lines, above a text that has no room beside it: until when,
//! what happens otherwise, and the action that fits.

use chrono::Utc;
use gpui::{Context, Div, FontWeight, div, prelude::*};
use letter_attention::{AnswerWay, CaseState};
use rust_i18n::t;

use super::{super::Reader, frame, time_words};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconButton, IconName, Pennant, dp},
    },
};

const PENNANT: f32 = 32.;

impl Reader {
    /// `None` when there is no open case, or while a value of it is corrected.
    pub(in crate::mail) fn short_card(&self, cx: &Context<Self>) -> Option<Div> {
        let file = self.dossier.as_ref()?.case.as_ref()?;
        if file.case.state != CaseState::NeedsMe || self.card.editing.is_some() {
            return None;
        }
        let palette = Palette::of(cx);
        let due = file.time_left(Utc::now());
        let (title, until) = time_words(file);
        let title = if until.is_empty() {
            title
        } else {
            format!("{title}, {until}")
        };
        let loss = file.case.content.consequence.as_ref();
        let note = loss.map(|loss| t!("card.quote", words = loss.text.trim()).into_owned());
        let goes_there = file.panel().is_some() && file.answer_way() != AnswerWay::Mail;
        let action = if goes_there {
            Button::new("open-panel", t!("case.open_panel"))
                .icon(IconName::ExternalLink)
                .key("O")
                .on_click(cx.listener(|this, _, _, cx| this.act(Session::open_panel, cx)))
        } else {
            Button::new("reply", t!("case.reply"))
                .icon(IconName::Reply)
                .key("R")
                .on_click(cx.listener(|this, _, window, cx| this.focus_reply(window, cx)))
        };
        let more = IconButton::new("whole-card", IconName::ChevronDown, t!("card.whole")).on_click(
            cx.listener(|this, _, _, cx| {
                this.card.is_unfolded = true;
                cx.notify();
            }),
        );
        let line = div()
            .py(dp(8.))
            .pr(dp(12.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .child(
                div()
                    .flex_none()
                    .child(Pennant::new(due.urgency(), due.words(), PENNANT)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(
                        note.map(|note| div().truncate().text_color(palette.muted).child(note)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(dp(6.))
                    .child(action.primary())
                    .child(more),
            );
        Some(div().child(frame(cx).child(line)))
    }
}
