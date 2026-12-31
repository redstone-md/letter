//! Notifications on Linux, with a sound and an urgency, which GPUI leaves out.

use std::collections::HashMap;

use futures::{
    channel::oneshot::{self, Receiver, Sender},
    future::{Either, select},
};
use gpui::{App, AppContext, AsyncApp};
use notify_rust::{Hint, Notification, NotificationResponse, Timeout, Urgency, get_capabilities};
use rust_i18n::t;

use super::{
    APP_ID, APP_NAME,
    herald::{Errand, Errands},
    toast::{Card, ToastFault, Way, in_time},
};

/// So long, in milliseconds, a code stands on the screen; it then lies in the
/// list of notifications.
const LOOKED_FOR: u32 = 60_000;

/// The notifications on the screen. Dropping an entry withdraws it.
pub(super) struct Toasts {
    errands: Errands,
    shown: HashMap<String, Sender<()>>,
}

impl Toasts {
    pub fn new(errands: Errands, _: &App) -> Self {
        Self {
            errands,
            shown: HashMap::new(),
        }
    }

    pub async fn show(&mut self, card: Card, cx: &AsyncApp) -> Result<Way, ToastFault> {
        let (keep, withdrawn) = oneshot::channel();
        let (taken, answer) = oneshot::channel();
        self.shown.insert(card.tag.clone(), keep);
        let errands = self.errands.clone();
        cx.background_spawn(stand(card, errands, taken, withdrawn))
            .detach();
        in_time(
            async { answer.await.unwrap_or(Err(ToastFault::NoAnswer)) },
            cx,
        )
        .await
    }

    pub fn withdraw(&mut self, tag: &str, _: &AsyncApp) {
        self.shown.remove(tag);
    }
}

/// Lives as long as the notification: its connection carries the clicks, and
/// some desktops take a notification away when its sender is gone.
async fn stand(
    card: Card,
    errands: Errands,
    taken: Sender<Result<Way, ToastFault>>,
    withdrawn: Receiver<()>,
) {
    let mut toast = Notification::new();
    toast
        .appname(APP_NAME)
        .summary(&card.title)
        .body(&escaped(&card.body))
        .icon(APP_ID)
        .hint(Hint::DesktopEntry(APP_ID.into()))
        .action("default", &t!("alert.open"));
    for (name, label) in &card.buttons {
        toast.action(name, label);
    }
    if card.is_silent {
        toast
            .urgency(Urgency::Normal)
            .hint(Hint::SuppressSound(true));
    } else if card.until.is_some() {
        // The user waits for it, and it must not lie over a presentation.
        toast
            .urgency(Urgency::Normal)
            .timeout(Timeout::Milliseconds(LOOKED_FOR))
            .sound_name("message-new-email");
    } else {
        // Critical ones stay on the screen until somebody closes them.
        toast
            .urgency(Urgency::Critical)
            .timeout(Timeout::Never)
            .sound_name("message-new-email");
    }
    let handle = match toast.show_async().await {
        Ok(handle) => handle,
        Err(error) => {
            // Nobody listens after the time limit.
            let _late = taken.send(Err(fault_of(&error)));
            return;
        }
    };
    // Without an answer the usual servers play it.
    let has_sound = get_capabilities().map_or(true, |capabilities| {
        capabilities.iter().any(|it| it == "sound")
    });
    let way = if has_sound {
        Way::Usual
    } else {
        Way::WithoutSound
    };
    let _late = taken.send(Ok(way));
    let tag = card.tag;
    let answer = handle.wait_for_action_async(|answer: &NotificationResponse| {
        let action = match answer {
            NotificationResponse::Default => None,
            NotificationResponse::Action(name) => Some(name.clone()),
            _ => return,
        };
        let _closed = errands.unbounded_send(Errand::Answered { tag, action });
    });
    if let Either::Right(_) = select(Box::pin(answer), withdrawn).await {
        handle.close_async().await;
    }
}

/// Desktops read the body as markup, and a sender writes what he likes.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The bus says by a name of its own that no program shows notifications.
fn fault_of(error: &notify_rust::error::Error) -> ToastFault {
    let reason = error.to_string();
    if reason.contains("DBus.Error.ServiceUnknown") {
        ToastFault::NoAnswer
    } else {
        ToastFault::Refused(reason)
    }
}
