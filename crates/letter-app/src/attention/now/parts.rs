//! The lines of Now that need a click, and its title.

use chrono::Utc;
use gpui::{Context, Div, SharedString, div, prelude::*};
use letter_attention::CaseId;
use rust_i18n::t;

use super::{
    super::{
        links::TextLink,
        now_lines::{more_pressing, more_unclear},
        summary_lines::{below, section_line},
        unclear::loading_words,
    },
    NowPage,
};
use crate::{
    session::{Page, Session},
    shared::{
        due::{Urgency, span},
        plural::{plural, plural_with},
        ui::dp,
    },
};

impl NowPage {
    /// Stands below the newest alerts of one kind.
    pub(super) fn alike(&self, id: CaseId, count: usize, cx: &Context<Self>) -> Div {
        let show = cx.listener(move |this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.unfold_alike(id, cx));
        });
        let case = self.session.read(cx).attention.case_on_screen(id);
        let who = case.map_or("", |(case, _)| case.who.as_str());
        let words = plural_with("now.alike", count as u64, &[("who", who)]);
        let id = SharedString::from(format!("alike {}", id.0));
        folded_line(TextLink::new(id, words, show))
    }

    pub(super) fn old_cases(&self, count: usize, is_open: bool, cx: &Context<Self>) -> Div {
        let toggle = cx.listener(|this, _, _, cx| {
            this.session.update(cx, Session::toggle_old_cases);
        });
        let form = if is_open { "now.old_open" } else { "now.old" };
        let words = plural(form, count as u64);
        below(folded_line(TextLink::new("old-cases", words, toggle)))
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
        let more = Some(more_unclear(session)).filter(|count| *count > 0);
        let more = more.map(|count| plural_with("now.more_unclear", count, &[("time", &age)]));
        let loading = loading_words(&session.attention.board.unclear);
        let pressing = Some(more_pressing(session)).filter(|count| *count > 0);
        let pressing = pressing.map(|count| plural("now.more_pressing", count));
        let sorting = session
            .attention
            .judging
            .is_going_on()
            .then(|| t!("unclear.sorting").into_owned());
        let words = [more, pressing, loading, sorting].into_iter().flatten();
        let words = words.collect::<Vec<_>>().join(" · ");
        let open = cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.show(Page::Unclear, cx));
        });
        div()
            .h(dp(32.))
            .px(dp(24.))
            .flex()
            .items_center()
            .child(TextLink::new("more-unclear", words, open))
    }
}

fn folded_line(link: TextLink) -> Div {
    div()
        .h(dp(36.))
        .px(dp(24.))
        .flex()
        .items_center()
        .child(link)
}

/// "6 cases need you, nearest in 21 h".
pub(super) fn title(session: &Session) -> SharedString {
    let count = session.waiting_cases().unwrap_or_default();
    if count == 0 {
        return t!("view.now").into_owned().into();
    }
    let cases = session.attention.fresh_cases();
    let now = Utc::now();
    let title = plural("now.title", count);
    let dues: Vec<_> = cases.map(|case| case.time_left(now)).collect();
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
