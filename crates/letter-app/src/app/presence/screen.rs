//! What the herald changes on the screen beside its notifications.

use std::collections::HashSet;

use gpui::AsyncApp;
use letter_attention::AlertId;

use super::{
    ToastFault, TrayState, Way, Wish,
    glance::accounts_not_read,
    herald::{Herald, Shown},
    plan::Plan,
    toast::Card,
};
use crate::app::triage::Unexamined;

impl Shown {
    /// The user read all of it after it was shown, here or elsewhere.
    pub(super) fn was_read_since(&self, read: &HashSet<AlertId>) -> bool {
        let is_read = |alert| read.contains(alert);
        self.was_unread && !self.alerts.is_empty() && self.alerts.iter().all(is_read)
    }
}

impl Herald {
    /// Mail that cannot be examined has no alert that a store could keep, so
    /// this one does not ask the stores.
    pub(super) async fn tell_unexamined(&mut self, cx: &mut AsyncApp) {
        let unexamined = cx.update(|cx| self.session.read(cx).unexamined());
        if unexamined == Unexamined::default() {
            self.has_told_unexamined = false;
        } else if !self.has_told_unexamined {
            let shown = self.toasts.show(Card::unexamined(unexamined), cx).await;
            self.has_told_unexamined = self.report(shown, cx);
        }
    }

    /// One that the desktop did not take is said at the next look.
    pub(super) async fn tell_troubles(&mut self, cx: &mut AsyncApp) {
        let untold = cx.update(|cx| {
            self.session.update(cx, |session, _| {
                std::mem::take(&mut session.presence.untold)
            })
        });
        for trouble in untold {
            let shown = self.toasts.show(trouble.card(), cx).await;
            if !self.report(shown, cx) {
                cx.update(|cx| {
                    self.session
                        .update(cx, |session, _| session.presence.untold.push(trouble));
                });
            }
        }
    }

    pub(super) fn withdraw_settled(&mut self, plan: &Plan, cx: &AsyncApp) {
        let settled: Vec<_> = self
            .shown
            .iter()
            .filter(|(_, shown)| {
                shown.was_read_since(&plan.read)
                    || !plan.standing.holds(&shown.target, &shown.alerts)
            })
            .map(|(tag, _)| tag.clone())
            .collect();
        for tag in settled {
            let shown = self.shown.remove(&tag);
            self.toasts.withdraw(&tag, cx);
            if let Some(shown) = shown.filter(|shown| shown.was_read_since(&plan.read)) {
                // What was read on the telephone does not ring again here. An
                // open case still has its reminders.
                self.note_opened(shown.alerts, cx);
            }
        }
    }

    pub(super) fn update_window(&self, plan: &Plan, cx: &mut AsyncApp) {
        let state = cx.update(|cx| {
            self.session.update(cx, |session, cx| {
                session.note_first_alert(plan.has_rung, cx);
                session.forget_blindness(cx);
                TrayState {
                    open: session.waiting_cases().unwrap_or_default() as usize + plan.unanswered,
                    accounts_not_read: accounts_not_read(session).len(),
                    are_accounts_unknown: session.presence.are_accounts_unknown,
                    language: rust_i18n::locale().to_string(),
                }
            })
        });
        let _closed = self.wishes.unbounded_send(Wish::Show(state));
    }

    /// Lets the window know whether alerts reach the user.
    pub(super) fn report(&self, shown: Result<Way, ToastFault>, cx: &mut AsyncApp) -> bool {
        if let Err(fault) = &shown {
            tracing::warn!(%fault, "a notification was not shown");
        }
        let is_shown = shown.is_ok();
        cx.update(|cx| {
            self.session
                .update(cx, |session, cx| session.note_way_of_alerts(shown, cx));
        });
        is_shown
    }
}
