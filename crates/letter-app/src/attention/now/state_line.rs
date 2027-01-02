//! What is wrong, or how far the mailboxes were read. One line that is always
//! there: only its words change, so that the rows below never move.

use std::time::{Duration, Instant};

use gpui::{Context, Div, div, prelude::*, px};
use letter_accounts::AccountId;
use letter_mail::FailureKind;
use rust_i18n::t;

use super::{super::claim::catching_up_words, NowPage};
use crate::{
    accounts::{fault_line, full_line, reason_words, summary},
    attention::links::TextLink,
    session::{Page, Session, data::DataState},
    settings::data::fault_words,
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{capitalized, grouped, plural},
        ui::{Button, FaultLine, TOOLTIP_DELAY, Tooltip, TypeScale, dp, float_shadow},
    },
};

/// With the room below it.
const HEIGHT: f32 = 44.;
/// From the press to the release.
const A_CLICK: Duration = Duration::from_millis(600);

#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// This page itself could not be read again.
    Unreadable,
    /// A mailbox that is not read.
    Mailbox(AccountId),
    /// Several that fail for one reason.
    Mailboxes(FailureKind, Vec<AccountId>),
    /// A mailbox that soon takes no new mail.
    Full(AccountId),
    /// The folder of the user got no copy for days.
    NoCopy,
    /// Mail that got lost between the places.
    NoPlace(u64),
}

/// The gravest first.
pub fn troubles(session: &Session) -> Vec<Trouble> {
    let mut troubles = Vec::new();
    if session.attention.is_unreadable {
        troubles.push(Trouble::Unreadable);
    }
    for (reason, mut accounts) in session.health.summary().faults {
        accounts.retain(|id| !session.is_asked_anew(id));
        if accounts.is_empty() {
            continue;
        }
        troubles.push(match accounts.as_slice() {
            [alone] => Trouble::Mailbox(alone.clone()),
            _ => Trouble::Mailboxes(reason, accounts),
        });
    }
    troubles.extend(session.nearly_full().cloned().map(Trouble::Full));
    troubles.extend(session.overdue_copy().map(|_| Trouble::NoCopy));
    let missing = session.attention.balance.missing();
    // Without cases the claim says it.
    if missing > 0 && !session.attention.board.needs_me.is_empty() {
        troubles.push(Trouble::NoPlace(missing));
    }
    troubles
}

impl NowPage {
    pub(super) fn state_line(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let mut lines = troubles(session)
            .into_iter()
            .filter_map(|trouble| self.trouble(&trouble, cx));
        let place = div().relative().flex_none().h(dp(HEIGHT)).px(dp(12.));
        let Some(first) = lines.next() else {
            let words = session.catching_up().as_ref().and_then(catching_up_words);
            let words = words.unwrap_or_else(|| summary(session));
            return place.child(
                div()
                    .h(dp(36.))
                    .px(dp(12.))
                    .flex()
                    .items_center()
                    .text_color(Palette::of(cx).muted)
                    .child(
                        div()
                            .id("state")
                            .min_w_0()
                            .truncate()
                            .role(gpui::Role::Label)
                            .aria_label(words.clone())
                            .tooltip_show_delay(TOOLTIP_DELAY)
                            .tooltip(Tooltip::of(words.clone(), None))
                            .child(words),
                    ),
            );
        };
        let others: Vec<_> = lines.collect();
        let count = others.len() as u64;
        let more = (count > 0).then(|| {
            let words = t!("now.and_more", count = grouped(count));
            let toggle = cx.listener(|this, _, _, cx| {
                // The press of this very click has closed them already.
                let closed = this.troubles_closed_at.take();
                let is_closing = closed.is_some_and(|at| at.elapsed() < A_CLICK);
                this.shows_troubles = !this.shows_troubles && !is_closing;
                cx.notify();
            });
            TextLink::new("more-troubles", words, toggle)
        });
        place
            .child(first.single("first-trouble").children(more))
            .when(self.shows_troubles && count > 0, |this| {
                this.child(self.more_troubles(others, cx))
            })
    }

    /// Floats over the list, which stays where it is.
    fn more_troubles(&self, lines: Vec<FaultLine>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let panel = div()
            .id("troubles")
            .absolute()
            .top(dp(40.))
            .left(dp(12.))
            .right(dp(12.))
            .max_h(dp(260.))
            .overflow_y_scroll()
            .occlude()
            .p(dp(8.))
            .flex()
            .flex_col()
            .gap(dp(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.shows_troubles = false;
                this.troubles_closed_at = Some(Instant::now());
                cx.notify();
            }))
            .children(lines);
        gpui::deferred(panel).with_priority(1)
    }

    fn trouble(&self, trouble: &Trouble, cx: &Context<Self>) -> Option<FaultLine> {
        match trouble {
            Trouble::Unreadable => Some(FaultLine::new(t!("now.unreadable"))),
            Trouble::Mailbox(id) => fault_line(&self.session, id, cx),
            Trouble::Mailboxes(reason, accounts) => Some(self.common_fault(*reason, accounts, cx)),
            Trouble::Full(id) => full_line(&self.session, id, cx),
            Trouble::NoCopy => self.no_copy(cx),
            Trouble::NoPlace(count) => Some(FaultLine::new(plural("now.no_place", *count))),
        }
    }

    /// Several mailboxes fail for the same reason, which is one line.
    fn common_fault(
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
                    session.check_account(account, cx);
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
    fn no_copy(&self, cx: &Context<Self>) -> Option<FaultLine> {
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
}

#[cfg(test)]
mod tests {
    use letter_mail::{MailboxSpace, Usage};

    use super::*;

    #[gpui::test]
    fn a_mailbox_is_named_once_it_is_nearly_full(cx: &mut gpui::TestAppContext) {
        let (session, cx) = crate::workspace::tests::open(cx);
        session.update(cx, |session, _| {
            let ids: Vec<_> = session.accounts.iter().map(|it| it.id.clone()).collect();
            for (id, used) in ids.iter().zip([96, 97]) {
                let space = MailboxSpace {
                    measured_at: chrono::Utc::now(),
                    bytes: Some(Usage { used, limit: 100 }),
                    messages: None,
                };
                session.upkeep.seen.spaces.insert(id.clone(), space);
            }
            let troubles = troubles(session);
            let full = troubles.iter().filter(|it| matches!(it, Trouble::Full(_)));
            assert_eq!(full.collect::<Vec<_>>(), [&Trouble::Full(ids[1].clone())]);
        });
    }
}
