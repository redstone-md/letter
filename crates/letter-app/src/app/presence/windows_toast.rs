//! Notifications on Windows with the sound and the scenario of a reminder,
//! which GPUI does not offer.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use futures::channel::oneshot;
use gpui::{App, AppContext as _, AsyncApp};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::{DateTime, IReference, PropertyValue, TypedEventHandler},
    UI::Notifications::{
        NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
    },
    core::{HSTRING, Interface as _},
};

use super::{
    APP_ID, gpui_toast,
    herald::{Errand, Errands},
    toast::{Card, ToastFault, Way, in_time},
    toast_xml::toast_xml,
    windows_identity::register,
};

/// Everything that Letter shows, for the notification centre.
const GROUP: &str = "letter";
/// Between 1601, where Windows begins to count, and 1970, in seconds.
const EPOCH: i64 = 11_644_473_600;

/// Kept, because a click in the notification centre may come hours later.
type Standing = Arc<Mutex<HashMap<String, ToastNotification>>>;

pub(super) struct Toasts {
    errands: Errands,
    shown: Standing,
    /// Without a sound, for a system that refuses the others.
    plain: gpui_toast::Toasts,
}

impl Toasts {
    pub fn new(errands: Errands, cx: &App) -> Self {
        cx.background_spawn(async {
            register();
            // Nobody hears a click on what an earlier run has shown.
            let cleared = ToastNotificationManager::History()
                .and_then(|history| history.ClearWithId(&HSTRING::from(APP_ID)));
            if let Err(error) = cleared {
                tracing::debug!(%error, "old notifications may stand in the centre");
            }
        })
        .detach();
        Self {
            plain: gpui_toast::Toasts::new(errands.clone(), cx),
            shown: Standing::default(),
            errands,
        }
    }

    pub async fn show(&mut self, card: Card, cx: &AsyncApp) -> Result<Way, ToastFault> {
        let (taken, answer) = oneshot::channel();
        let (own, errands, standing) = (card.clone(), self.errands.clone(), self.shown.clone());
        // The call waits for another process and may run window procedures
        // while GPUI is borrowed.
        let spawned = std::thread::Builder::new()
            .name("toast".into())
            .spawn(move || {
                let _late = taken.send(show(&own, errands, &standing));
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

    pub fn withdraw(&mut self, tag: &str, cx: &AsyncApp) {
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        if shown.remove(tag).is_none() {
            return self.plain.withdraw(tag, cx);
        }
        let tag = HSTRING::from(tag);
        cx.background_spawn(async move {
            let (group, app) = (HSTRING::from(GROUP), HSTRING::from(APP_ID));
            let removed = ToastNotificationManager::History()
                .and_then(|history| history.RemoveGroupedTagWithId(&tag, &group, &app));
            // One that the user has closed is not there any more.
            if let Err(error) = removed {
                tracing::debug!(%error, "a notification was not withdrawn");
            }
        })
        .detach();
    }
}

fn show(card: &Card, errands: Errands, standing: &Standing) -> Result<Way, ToastFault> {
    let refused = |error: windows::core::Error| ToastFault::Refused(error.to_string());
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
        .map_err(refused)?;
    // Showing says "done" even when the user switched notifications off. Unknown
    // counts as switched on, because the attempt then decides.
    let setting = notifier.Setting();
    if setting.is_ok_and(|setting| setting != NotificationSetting::Enabled) {
        return Err(ToastFault::SwitchedOff);
    }
    let toast = build(card, errands).map_err(refused)?;
    notifier.Show(&toast).map_err(refused)?;
    let mut standing = standing.lock().unwrap_or_else(PoisonError::into_inner);
    standing.insert(card.tag.clone(), toast);
    Ok(Way::Usual)
}

fn build(card: &Card, errands: Errands) -> windows::core::Result<ToastNotification> {
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(toast_xml(card)))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    toast.SetTag(&HSTRING::from(&card.tag))?;
    toast.SetGroup(&HSTRING::from(GROUP))?;
    toast.SetExpiresOnReboot(true)?;
    if let Some(until) = card.until {
        // It must also go when Letter ends before the code does.
        let ticks = (until.timestamp() + EPOCH) * 10_000_000;
        let moment = PropertyValue::CreateDateTime(DateTime {
            UniversalTime: ticks,
        })?;
        toast.SetExpirationTime(&moment.cast::<IReference<DateTime>>()?)?;
    }
    let tag = card.tag.clone();
    toast.Activated(&TypedEventHandler::new(
        move |_, answer: windows::core::Ref<'_, windows::core::IInspectable>| {
            let answer = answer
                .as_ref()
                .and_then(|it| it.cast::<ToastActivatedEventArgs>().ok());
            let action = answer
                .and_then(|answer| answer.Arguments().ok())
                .map(|name| name.to_string());
            let _closed = errands.unbounded_send(Errand::Answered {
                tag: tag.clone(),
                action,
            });
            Ok(())
        },
    ))?;
    Ok(toast)
}
