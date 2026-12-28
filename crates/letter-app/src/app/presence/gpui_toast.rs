//! Notifications through GPUI: on macOS, and on Windows where nothing better
//! works. They have no sound on Windows.

use gpui::{App, AsyncApp, SystemNotification, SystemNotificationAction};

use super::{
    herald::{Errand, Errands},
    toast::{Card, ToastFault, Way},
};

const WAY: Way = if cfg!(target_os = "macos") {
    Way::Usual
} else {
    Way::WithoutSound
};

pub(super) struct Toasts {}

impl Toasts {
    pub fn new(errands: Errands, cx: &App) -> Self {
        cx.on_system_notification_response(move |answer, _| {
            let _closed = errands.unbounded_send(Errand::Answered {
                tag: answer.tag.to_string(),
                action: answer.action_id.map(|name| name.to_string()),
            });
        });
        Self {}
    }

    /// GPUI does not say whether the system took it.
    pub async fn show(&mut self, card: Card, cx: &AsyncApp) -> Result<Way, ToastFault> {
        let actions = card
            .buttons
            .into_iter()
            .map(|(name, label)| SystemNotificationAction {
                id: name.into(),
                label: label.into(),
            });
        let notification = SystemNotification {
            tag: card.tag.into(),
            title: card.title.into(),
            body: card.body.into(),
            actions: actions.collect(),
        };
        cx.update(|cx| cx.show_system_notification(notification));
        Ok(WAY)
    }

    pub fn withdraw(&mut self, tag: &str, cx: &AsyncApp) {
        cx.update(|cx| cx.dismiss_system_notification(tag)).detach();
    }
}
