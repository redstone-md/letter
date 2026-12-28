//! What a click on a notification does.

use chrono::{TimeDelta, Utc};
use gpui::{AppContext as _, AsyncApp, ClipboardItem};
use letter_attention::{AlertBook as _, SignalLog as _};

use super::{
    Target, Wish,
    herald::Herald,
    toast::{COPY, LATER},
};

impl Herald {
    pub(super) fn answer(&mut self, tag: &str, action: Option<&str>, cx: &mut AsyncApp) {
        // A click on one that an earlier run has shown opens Now.
        let shown = self.shown.remove(tag);
        self.toasts.withdraw(tag, cx);
        let snooze = shown.as_ref().and_then(|shown| shown.snooze.clone());
        let code = shown.as_ref().and_then(|shown| shown.code.clone());
        let alerts = shown.as_ref().map(|shown| shown.alerts.clone());
        let services = self.services.clone();
        match (action, snooze, code) {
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
            (Some(COPY), _, Some(code)) => {
                cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(code)));
            }
            _ => {
                let target = shown.map(|shown| shown.target).unwrap_or(Target::Now);
                let _closed = self.wishes.unbounded_send(Wish::Open(Some(target)));
            }
        }
        cx.background_spawn(async move {
            for alert in alerts.unwrap_or_default() {
                if let Err(error) = services.work.opened(alert) {
                    tracing::warn!(%error, "an answered alert may be repeated");
                }
            }
        })
        .detach();
    }
}
