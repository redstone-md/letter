//! Questions to GitHub: once a day, and when the user presses the button.

use chrono::{TimeDelta, Utc};
use gpui::Context;
use letter_updates::{Answer, UpdateError};
use rust_i18n::t;

use crate::session::Session;

impl Session {
    pub fn set_daily_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.updates.daily = on);
        if on {
            self.updates.next = None;
            self.look_for_update(cx);
        }
    }

    /// Called every minute. `Updates` knows when a day has passed, also over
    /// restarts.
    pub(in crate::session) fn look_for_update(&mut self, cx: &mut Context<Self>) {
        if self.updates.end_rest(Utc::now()) {
            cx.notify();
        }
        let is_wanted = self.settings.updates.daily;
        let is_early = self.updates.next.is_some_and(|next| Utc::now() < next);
        let Some(updater) = self.services.updates.as_ref() else {
            return;
        };
        if !is_wanted || is_early || !self.updates.may_ask() {
            return;
        }
        let updates = updater.updates.clone();
        let asking = self.services.runtime.spawn(async move {
            let answer = updates.ask_daily(is_wanted).await;
            (answer, updates.next_question().ok())
        });
        self.updates.is_asking = true;
        cx.spawn(async move |this, cx| {
            let told = asking.await;
            this.update(cx, |session, cx| {
                session.updates.is_asking = false;
                let Ok((answer, next)) = told else { return };
                // Without a time to wait for, every minute would ask the disk.
                session.updates.next = next.or(Some(Utc::now() + TimeDelta::hours(1)));
                match answer {
                    Ok(None) => return,
                    Ok(Some(answer)) => session.take_answer(answer, cx),
                    // Nobody asked for it, so nobody is told that it failed.
                    Err(error) => tracing::info!(%error, "no use of the daily question"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "Check now".
    pub fn check_for_update(&mut self, cx: &mut Context<Self>) {
        let Some(updater) = self.services.updates.as_ref() else {
            return;
        };
        if !self.updates.may_ask() {
            return;
        }
        let updates = updater.updates.clone();
        let asking = self
            .services
            .runtime
            .spawn(async move { updates.ask_now().await });
        self.updates.is_asking = true;
        self.updates.question_fault = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = asking.await;
            this.update(cx, |session, cx| {
                session.updates.is_asking = false;
                match answer {
                    Ok(Ok(answer)) => session.take_answer(answer, cx),
                    Ok(Err(error)) => session.note_silence(error),
                    Err(error) => tracing::error!(%error, "the question ended early"),
                }
                // Who asks sees the answer here and needs no notification.
                session.updates.untold = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn take_answer(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let state = &mut self.updates;
        (state.answered, state.question_fault) = (Some(Utc::now()), None);
        let offer = match answer {
            Answer::UpToDate => None,
            Answer::Newer(offer) => Some(*offer),
        };
        let loading = state.download.as_ref().map(|it| it.version.clone());
        state.take_offer(offer);
        let Some(loading) = loading.filter(|_| state.download.is_none()) else {
            return;
        };
        if state.offer.is_some() {
            // Whoever wanted the update wants the newest one.
            state.untold = None;
            self.download_update(cx);
        } else {
            self.tell(t!("updates.withdrawn", version = loading), cx);
        }
    }

    fn note_silence(&mut self, error: UpdateError) {
        tracing::warn!(%error, "no use of the answer about updates");
        self.updates.question_fault = Some(error);
    }
}
