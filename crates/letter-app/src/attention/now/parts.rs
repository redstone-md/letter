//! The lines of Now that need a click, and its title.

use chrono::Utc;
use gpui::{Context, Div, SharedString, div, prelude::*};
use rust_i18n::t;

use super::{
    super::{
        links::TextLink,
        now_lines::more_unclear,
        summary_lines::{below, section_line},
    },
    NowPage,
};
use crate::{
    session::{Page, Session},
    shared::{
        due::{Urgency, span},
        palette::Palette,
        plural::{plural, plural_with},
        ui::{Button, FaultLine, TypeScale, dp},
    },
};

impl NowPage {
    /// Every mailbox fails for the same reason, which is one line.
    pub(super) fn common_fault(&self, cx: &Context<Self>) -> FaultLine {
        let session = self.session.read(cx);
        let reason = session.health.summary().common_reason;
        let reason = reason.map_or_else(String::new, |reason| {
            t!(format!("failure.{}", reason.as_str())).into_owned()
        });
        let open = cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.show(Page::Accounts, cx));
        });
        FaultLine::new(t!("safety.none_read", reason = reason)).action(
            Button::new("open-accounts", t!("act.open"))
                .small()
                .on_click(open),
        )
    }

    pub(super) fn withheld(&self, count: usize, cx: &Context<Self>) -> Div {
        let show = cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.release_rows(cx));
        });
        let words = plural("now.new", count as u64);
        div()
            .h(dp(36.))
            .px(dp(24.))
            .flex()
            .items_center()
            .child(TextLink::new("withheld", words, show))
    }

    pub(super) fn unclear_head(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let count = session.attention.board.unclear.total;
        let sort_out = cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.show(Page::Unclear, cx));
        });
        let head = section_line(t!("place.unclear").into_owned(), Some(count), cx)
            .child(div().flex_1())
            .child(TextLink::new("sort-out", t!("act.sort_out"), sort_out).keys("G U"));
        below(head)
    }

    pub(super) fn more_unclear(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let oldest = session.attention.board.unclear.oldest;
        let age = oldest.map_or_else(String::new, |at| span(Utc::now() - at));
        let words = plural_with("now.more_unclear", more_unclear(session), &[("time", &age)]);
        div()
            .h(dp(32.))
            .px(dp(24.))
            .flex()
            .items_center()
            .type_body()
            .text_color(Palette::of(cx).muted)
            .child(words)
    }
}

/// "6 cases need you, nearest in 21 h".
pub(super) fn title(session: &Session) -> SharedString {
    let cases = &session.attention.board.needs_me;
    if cases.is_empty() {
        return t!("view.now").into_owned().into();
    }
    let now = Utc::now();
    let title = plural("now.title", cases.len() as u64);
    let dues: Vec<_> = cases.iter().map(|case| case.time_left(now)).collect();
    let late = dues.iter().filter(|due| due.urgency() == Urgency::Passed);
    let late = late.count() as u64;
    let next = dues
        .iter()
        .find(|due| !matches!(due.urgency(), Urgency::Undated | Urgency::Passed) && due.has_date());
    let rest = match next {
        _ if late > 0 => plural("now.late", late),
        Some(due) if matches!(due.urgency(), Urgency::Hours | Urgency::Day) => {
            t!("now.nearest_in", time = due.words()).into_owned()
        }
        Some(due) => t!("now.nearest_on", time = due.words()).into_owned(),
        None => return title.into(),
    };
    format!("{title}, {rest}").into()
}
