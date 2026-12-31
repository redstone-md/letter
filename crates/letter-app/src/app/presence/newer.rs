//! That there is a newer Letter. It is said once, and never at night.

use chrono::Utc;
use gpui::{AppContext as _, AsyncApp};
use rust_i18n::t;

use super::{clock::DayClock, herald::Herald, toast::Card};
use crate::shared::zone::local_zone;

impl Herald {
    /// Says nothing while somebody looks at the window, where a line says it.
    pub(super) async fn tell_newer(&mut self, cx: &mut AsyncApp) {
        let untold = cx.update(|cx| {
            let is_seen = cx.active_window().is_some();
            self.session.update(cx, |session, _| {
                let clock = DayClock {
                    zone: local_zone(),
                    settings: &session.settings.notifications,
                };
                if clock.night_at(Utc::now()).is_some() {
                    return None;
                }
                session.updates.untold.take().filter(|_| !is_seen)
            })
        });
        let Some(version) = untold else { return };
        let (services, asked) = (self.services.clone(), version.clone());
        let noting = cx.background_spawn(async move {
            let updates = &services.updates.as_ref()?.updates;
            updates.may_announce(&asked).ok()
        });
        // Written down first: silence is better than the same every day.
        if noting.await != Some(true) {
            return;
        }
        let card = Card {
            tag: "newer-letter".to_owned(),
            title: t!("updates.out", version = version).into_owned(),
            body: t!("updates.out_hint").into_owned(),
            buttons: Vec::new(),
            is_silent: true,
            until: None,
        };
        // Whether alerts about mail work is not measured by this.
        if let Err(fault) = self.toasts.show(card, cx).await {
            tracing::debug!(%fault, "the new version was not announced");
        }
    }
}
