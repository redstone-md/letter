//! The sheet before an older copy takes the place of what is here.

use gpui::{Context, Div, div, prelude::*};
use letter_work::WorkSince;
use rust_i18n::t;

use super::sheet::{DataSheet, Parts};
use crate::{
    session::data::{BackStage, GoingBack},
    shared::{
        dates::DateLabel,
        errors::describe,
        palette::Palette,
        plural::grouped,
        ui::{FaultLine, Working, dp},
    },
};

impl DataSheet {
    pub(super) fn going_back(&self, asked: &GoingBack, cx: &Context<Self>) -> Parts {
        let words = |key: &str| t!(format!("data.back.{key}")).into_owned();
        let waiting = |key: &'static str| Working::new(key, words(key)).patient();
        let date = DateLabel::new(asked.copy.taken).full();
        let text = div().p(dp(24.)).flex().flex_col().gap(dp(12.));
        let (cancel, close) = (
            t!("data.sheet.cancel").into_owned(),
            t!("data.sheet.close").into_owned(),
        );
        let (body, foot) = match &asked.stage {
            BackStage::Counting => (
                text.child(waiting("counting")),
                div().child(self.cancel(cancel, cx)),
            ),
            BackStage::Working => (text.child(waiting("working")), div()),
            BackStage::Failed(error) => {
                let reason = describe(error);
                let words = t!("data.back.failed", reason = reason).into_owned();
                let foot = div().child(self.cancel(close, cx));
                (text.child(FaultLine::new(words)), foot)
            }
            BackStage::Asking(since) if since.waiting > 0 => {
                let count = grouped(since.waiting);
                let waiting = t!("data.back.waiting", count = count).into_owned();
                let foot = div().child(self.cancel(close, cx));
                (text.child(FaultLine::new(waiting)), foot)
            }
            BackStage::Asking(since) => {
                let body = text
                    .child(words("lead"))
                    .child(newer(since, cx))
                    .child(words("way_back"));
                let foot = div()
                    .child(self.cancel(cancel, cx))
                    .child(self.answer(words("accept"), cx));
                (body, foot)
            }
        };
        Parts {
            title: t!("data.back.title", date = date).into_owned(),
            aside: None,
            body,
            foot,
        }
    }
}

/// What the copy does not have.
fn newer(since: &WorkSince, cx: &Context<DataSheet>) -> Div {
    let counts = [
        ("cases", since.cases),
        ("decisions", since.decisions),
        ("drafts", since.drafts),
        ("sent", since.sent),
        ("unconfirmed", since.unconfirmed),
    ];
    let counts = counts.into_iter().filter(|(_, count)| *count > 0);
    let mut counts = counts.peekable();
    let muted = Palette::of(cx).muted;
    if counts.peek().is_none() {
        let words = t!("data.back.nothing_newer").into_owned();
        return div().text_color(muted).child(words);
    }
    let words = |(key, count)| {
        let count = grouped(count);
        div().child(t!(format!("data.sheet.{key}"), count = count).into_owned())
    };
    div()
        .child(t!("data.back.newer").into_owned())
        .child(div().pt(dp(4.)).pl(dp(12.)).children(counts.map(words)))
        .when(since.cases > 0, |this| {
            let words = t!("data.back.cases_again").into_owned();
            this.child(div().pt(dp(4.)).text_color(muted).child(words))
        })
}
