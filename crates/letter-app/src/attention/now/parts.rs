//! The lines of Now that need a click, and its title.

use chrono::Utc;
use gpui::{Context, Div, SharedString, div, prelude::*};
use letter_accounts::AccountId;
use letter_attention::CaseId;
use letter_mail::FailureKind;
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
    accounts::reason_words,
    session::{Page, Session, data::DataState},
    settings::data::fault_words,
    shared::{
        dates::DateLabel,
        due::{Urgency, span},
        plural::{capitalized, plural, plural_with},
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
        let session = self.session.read(cx);
        let failing = accounts.iter().filter_map(|id| session.account(id));
        let cause = reason_words(reason, failing);
        let total = accounts.len() as u64;
        let count = plural("claim.mailboxes", total);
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
        let words = if reason == FailureKind::NotSignedIn {
            plural("now.need_sign_in", total)
        } else {
            t!(
                "now.common_fault",
                cause = capitalized(&cause),
                count = count
            )
            .into_owned()
        };
        FaultLine::new(words).action(Button::new("common-fault", label).small().on_click(act))
    }

    /// The disk with the user's own copies may be lying in a drawer.
    pub(super) fn no_copy(&self, cx: &Context<Self>) -> Option<FaultLine> {
        let session = self.session.read(cx);
        let (copies, last) = session.overdue_copy()?;
        let folder = copies.folder.display();
        let mut words = match last {
            Some(last) => {
                let date = DateLabel::new(last).full();
                t!("data.overdue", folder = folder, date = date)
            }
            None => t!("data.overdue_first", folder = folder),
        }
        .into_owned();
        let state = session.area::<DataState>();
        let last_try = state.and_then(|state| state.copying.as_ref());
        if let Some(Err(fault)) = last_try {
            words = format!("{words}. {}", fault_words(fault));
        }
        let folder = copies.folder.clone();
        let again = Button::new("copy-now", t!("data.copy_now"))
            .small()
            .disabled(state.is_some_and(|state| state.is_copying))
            .on_click(cx.listener(move |this, _, _, cx| {
                let folder = Some(folder.clone());
                this.session
                    .update(cx, |session, cx| session.copy_into(folder, cx));
            }));
        Some(FaultLine::new(words).action(again))
    }

    pub(super) fn withheld(&self, count: usize, cx: &Context<Self>) -> Div {
        let show = cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.release_rows(cx));
        });
        let words = plural("now.new", count as u64);
        folded_line(TextLink::new("withheld", words, show))
    }

    /// Stands below the newest alerts of one kind.
    pub(super) fn alike(&self, id: CaseId, count: usize, cx: &Context<Self>) -> Div {
        let show = cx.listener(move |this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.unfold_alike(id, cx));
        });
        let mut cases = self.session.read(cx).attention.board.needs_me.iter();
        let who = cases.find(|case| case.id == id).map(|case| &case.who);
        let who = who.map_or("", String::as_str);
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
        let sorting = (session.attention.judging > 0).then(|| t!("unclear.sorting").into_owned());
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
