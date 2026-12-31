//! What a click on a notification does.

use chrono::{TimeDelta, Utc};
use gpui::{AppContext as _, AsyncApp};
use letter_attention::{AlertBook as _, AlertId, ReturnItem, SignalLog as _};

use super::{
    Target, Wish,
    herald::{Herald, Shown},
    toast::{COPY, DONE, LATER},
};
use crate::{app::triage::Command, at_hand::copy_code};

impl Herald {
    pub(super) fn answer(&mut self, tag: &str, action: Option<&str>, cx: &mut AsyncApp) {
        // A click on one that an earlier run has shown opens Now.
        let shown = self.shown.remove(tag);
        self.toasts.withdraw(tag, cx);
        let snooze = shown.as_ref().and_then(|shown| shown.snooze.clone());
        let alerts = shown.as_ref().map(|shown| shown.alerts.clone());
        let services = self.services.clone();
        match (action, snooze, &shown) {
            (Some(LATER), Some(note), _) => {
                let until = Utc::now() + TimeDelta::hours(1);
                cx.background_spawn(async move {
                    if let Err(error) = services.work.note(&[(note, until)]) {
                        tracing::error!(%error, "an alert will not come back in an hour");
                    }
                })
                .detach();
                return;
            }
            (
                Some(COPY),
                _,
                Some(Shown {
                    code: Some(code), ..
                }),
            ) => {
                let code = code.code.copied();
                cx.update(|cx| copy_code(code, cx, |_, _| {}));
            }
            (
                Some(DONE),
                _,
                Some(Shown {
                    target: Target::Case(case),
                    ..
                }),
            ) => {
                let item = ReturnItem::Case(*case);
                cx.update(|cx| {
                    self.session
                        .update(cx, |session, cx| session.decide(item, Command::Done, cx));
                });
            }
            _ => {
                let target = shown.map(|shown| shown.target).unwrap_or(Target::Now);
                let _closed = self.wishes.unbounded_send(Wish::Open(Some(target)));
            }
        }
        self.note_opened(alerts.unwrap_or_default(), cx);
    }

    /// They are not told again.
    pub(super) fn note_opened(&self, alerts: Vec<AlertId>, cx: &AsyncApp) {
        let services = self.services.clone();
        cx.background_spawn(async move {
            for alert in alerts {
                if let Err(error) = services.work.opened(alert) {
                    tracing::warn!(%error, "an answered alert may be repeated");
                }
            }
        })
        .detach();
    }
}
