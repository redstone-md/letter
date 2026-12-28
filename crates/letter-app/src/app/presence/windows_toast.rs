//! Notifications on Windows with the sound and the scenario of a reminder,
//! which GPUI does not offer.

use futures::channel::oneshot;
use gpui::{App, AsyncApp};
use tauri_winrt_notification::{Scenario, Sound, Toast};
use windows::{
    UI::Notifications::{NotificationSetting, ToastNotificationManager},
    core::HSTRING,
};

use super::{
    APP_ID, APP_NAME, gpui_toast,
    herald::{Errand, Errands},
    toast::{Card, ToastFault, Way, in_time},
};

pub(super) struct Toasts {
    errands: Errands,
    /// Without a sound, for a system that refuses the others.
    plain: gpui_toast::Toasts,
}

impl Toasts {
    pub fn new(errands: Errands, cx: &App) -> Self {
        // Without a name Windows shows nothing of a program that has no
        // shortcut in the start menu.
        let named = windows_registry::CURRENT_USER
            .create(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))
            .and_then(|key| key.set_string("DisplayName", APP_NAME));
        if let Err(error) = named {
            tracing::warn!(%error, "Windows does not know the name of Letter");
        }
        Self {
            plain: gpui_toast::Toasts::new(errands.clone(), cx),
            errands,
        }
    }

    pub async fn show(&mut self, card: Card, cx: &AsyncApp) -> Result<Way, ToastFault> {
        let (taken, answer) = oneshot::channel();
        let (own, errands) = (card.clone(), self.errands.clone());
        // The call waits for another process and may run window procedures
        // while GPUI is borrowed.
        let spawned = std::thread::Builder::new()
            .name("toast".into())
            .spawn(move || {
                let _late = taken.send(show(own, errands));
            });
        if let Err(error) = spawned {
            return Err(ToastFault::Refused(error.to_string()));
        }
        let shown = in_time(
            async { answer.await.unwrap_or(Err(ToastFault::NoAnswer)) },
            cx,
        )
        .await;
        match shown {
            Err(ToastFault::Refused(reason)) => {
                tracing::warn!(%reason, "a notification is shown without a sound");
                self.plain.show(card, cx).await
            }
            shown => shown,
        }
    }

    /// The library cannot take back what it has shown.
    pub fn withdraw(&mut self, tag: &str, cx: &AsyncApp) {
        self.plain.withdraw(tag, cx);
    }
}

fn show(card: Card, errands: Errands) -> Result<Way, ToastFault> {
    // Showing says "done" even when the user switched notifications off.
    if is_switched_off() {
        return Err(ToastFault::SwitchedOff);
    }
    let mut toast = Toast::new(APP_ID)
        .title(&card.title)
        .text1(&card.body)
        .add_button(&rust_i18n::t!("alert.open"), "open");
    for (name, label) in &card.buttons {
        toast = toast.add_button(label, name);
    }
    toast = if card.is_silent {
        toast.sound(None)
    } else {
        toast
            .scenario(Scenario::Reminder)
            .sound(Some(Sound::Reminder))
    };
    toast
        .on_activated(move |action| {
            let _closed = errands.unbounded_send(Errand::Answered {
                tag: card.tag.clone(),
                action,
            });
            Ok(())
        })
        .show()
        .map(|()| Way::Usual)
        .map_err(|error| ToastFault::Refused(error.to_string()))
}

/// Unknown counts as switched on, because the attempt then decides.
fn is_switched_off() -> bool {
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
        .and_then(|notifier| notifier.Setting())
        .is_ok_and(|setting| setting != NotificationSetting::Enabled)
}
