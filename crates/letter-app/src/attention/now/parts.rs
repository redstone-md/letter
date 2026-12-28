//! The lines of Now that need a click, and its title.

use chrono::Utc;
use gpui::{Context, Div, SharedString, div, prelude::*};
use letter_accounts::AccountId;
use letter_mail::FailureKind;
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
        plural::{capitalized, plural},
        ui::{Button, FaultLine, dp},
    },
};

impl NowPage {
    /// Several mailboxes fail for the same reason, which is one line.
    pub(super) fn common_fault(
        &self,
        reason: FailureKind,
        accounts: &[AccountId],
        cx: &Context<Self>,
    ) -> FaultLine {
        let cause = t!(format!("failure.{}", reason.as_str())).into_owned();
        let count = plural("claim.mailboxes", accounts.len() as u64);
        let needs_form = reason.needs_user() || reason == FailureKind::ServerNotFound;
        let label = if needs_form {
            t!("claim.open_accounts")
        } else {
            t!("health.try_again")
        };
        let accounts = accounts.to_vec();
        let act = cx.listener(move |this, _, _, cx| {
            this.session.update(cx, |session, cx| {
                if needs_form {
                    return session.show(Page::Accounts, cx);
                }
                for account in &accounts {
                    session.synchronize_account(account);
                }
            });
        });
        let words = t!(
            "now.common_fault",
            cause = capitalized(&cause),
            count = count
        );
        FaultLine::new(words).action(Button::new("common-fault", label).small().on_click(act))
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
        let words = plural("now.more_unclear", more_unclear(session)).replace("%{time}", &age);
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

/// "6 cases need you, nearest in 21 h".
pub(super) fn title(session: &Session) -> SharedString {
    let cases = &session.attention.board.needs_me;
    if cases.is_empty() || session.waiting_cases().is_none() {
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
