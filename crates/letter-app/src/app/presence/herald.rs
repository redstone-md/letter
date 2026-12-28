//! Looks at what has to be told and tells it, one look after another.

use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use futures::{
    FutureExt as _, StreamExt as _,
    channel::mpsc::{self, UnboundedReceiver},
    select_biased,
};
use gpui::{App, AppContext as _, AsyncApp, Entity};
use letter_attention::AlertId;

#[cfg(target_os = "macos")]
use super::gpui_toast::Toasts;
#[cfg(target_os = "linux")]
use super::linux_toast::Toasts;
#[cfg(windows)]
use super::windows_toast::Toasts;
use super::{
    ToastFault, TrayState, Way, Wish, Wishes,
    glance::accounts_not_read,
    look::Look,
    plan::{Pace, Plan, Signal, Target},
    reading::{Reading, SEEN},
    toast::Card,
    words::Words,
};
use crate::{
    app::{services::Services, triage::Fault},
    session::Session,
};

/// Without news the clock alone may ask for something.
const PULSE: Duration = Duration::from_secs(30);
/// What several events change is looked at once.
const GATHERING: Duration = Duration::from_secs(1);
/// Between two looks nothing longer happens while the computer is awake.
const ASLEEP: TimeDelta = TimeDelta::minutes(3);
/// After the desktop refused.
const RETRY: TimeDelta = TimeDelta::minutes(1);
/// After a notification that could not be marked as told.
const UNWRITTEN: TimeDelta = TimeDelta::minutes(10);

/// What makes the herald look or act.
#[derive(Debug)]
pub(super) enum Errand {
    /// Something changed.
    Look,
    /// The user clicked on a notification.
    Answered {
        tag: String,
        action: Option<String>,
    },
    Test,
}

pub(super) type Errands = mpsc::UnboundedSender<Errand>;

/// A notification that may still stand on the screen.
pub(super) struct Shown {
    pub target: Target,
    pub alerts: Vec<AlertId>,
    pub snooze: Option<String>,
    pub code: Option<String>,
}

pub(super) struct Herald {
    pub(super) session: Entity<Session>,
    pub(super) services: Arc<Services>,
    pub(super) wishes: Wishes,
    pub(super) toasts: Toasts,
    pub(super) shown: HashMap<String, Shown>,
    recent: Vec<DateTime<Utc>>,
    last_bundle: Option<DateTime<Utc>>,
    pub(super) resumed_at: DateTime<Utc>,
    looked_at: DateTime<Utc>,
    pub(super) reading: Option<Reading>,
    /// The last look failed.
    is_blind: bool,
    silent_until: Option<DateTime<Utc>>,
    /// Notifications that the desktop did not want, and when to try again.
    refused: HashMap<String, DateTime<Utc>>,
}

impl Herald {
    pub fn new(session: Entity<Session>, wishes: Wishes, toasts: Toasts, cx: &App) -> Self {
        let now = Utc::now();
        Self {
            services: session.read(cx).services.clone(),
            session,
            wishes,
            toasts,
            shown: HashMap::new(),
            recent: Vec::new(),
            last_bundle: None,
            resumed_at: now,
            looked_at: now,
            reading: None,
            is_blind: false,
            silent_until: None,
            refused: HashMap::new(),
        }
    }

    /// Runs until the program ends.
    pub async fn run(mut self, mut errands: UnboundedReceiver<Errand>, cx: &mut AsyncApp) {
        loop {
            self.look(cx).await;
            let pause = match &self.reading {
                Some(reading) if reading.is_just_open() => SEEN,
                _ => PULSE,
            };
            let mut pause = cx.background_executor().timer(pause).fuse();
            let mut is_gathering = false;
            loop {
                let errand = select_biased! {
                    errand = errands.next() => errand,
                    () = pause => break,
                };
                match errand {
                    None => return,
                    Some(Errand::Look) if is_gathering => {}
                    Some(errand) => {
                        self.run_errand(errand, cx).await;
                        is_gathering = true;
                        pause = cx.background_executor().timer(GATHERING).fuse();
                    }
                }
            }
        }
    }

    async fn run_errand(&mut self, errand: Errand, cx: &mut AsyncApp) {
        match errand {
            Errand::Look => {}
            Errand::Answered { tag, action } => self.answer(&tag, action.as_deref(), cx),
            Errand::Test => {
                let shown = self.toasts.show(Card::test(), cx).await;
                self.report(shown, cx);
            }
        }
    }

    async fn look(&mut self, cx: &mut AsyncApp) {
        let now = Utc::now();
        self.follow_clock(now);
        let (glance, words) = self.glance(now, cx);
        self.recent.retain(|at| now - *at < TimeDelta::hours(1));
        let (recent, last_bundle) = (self.recent.clone(), self.last_bundle);
        let services = self.services.clone();
        let looking = cx.background_spawn(async move {
            let mut look = Look::take(glance, &services.store, &services.work)?;
            look.recent = recent;
            look.last_bundle = last_bundle;
            let plan = look.plan();
            plan.settle(&services.work, now)?;
            Ok::<_, Fault>(plan)
        });
        let plan = match looking.await {
            Ok(plan) => plan,
            Err(fault) => {
                // The next look tries again; nothing was marked as told.
                tracing::warn!(%fault, "what has to be told is not known");
                // A file may be busy for once.
                if std::mem::replace(&mut self.is_blind, true) {
                    self.report(Err(ToastFault::Unknown(fault.to_string())), cx);
                }
                return;
            }
        };
        self.is_blind = false;
        self.withdraw_settled(&plan, cx);
        self.update_window(&plan, cx);
        self.refused.retain(|_, until| now < *until);
        for signal in plan.signals {
            if self.silent_until.is_some_and(|until| now < until) {
                return;
            }
            // One that the desktop does not want must not hold back the others.
            if !self.refused.contains_key(&signal.tag) {
                self.tell(signal, &words, cx).await;
            }
        }
    }

    /// Notices a sleep, and a clock that was set back: everything that is
    /// counted from a moment in the future would wait for it in silence.
    fn follow_clock(&mut self, now: DateTime<Utc>) {
        let is_set_back = now < self.looked_at;
        if is_set_back {
            self.recent.clear();
            self.last_bundle = None;
            self.silent_until = None;
            self.refused.clear();
        }
        if is_set_back || now - self.looked_at > ASLEEP {
            self.resumed_at = now;
        }
        self.looked_at = now;
    }

    /// Shows a signal and marks it as told afterwards.
    async fn tell(&mut self, signal: Signal, words: &Words, cx: &mut AsyncApp) {
        let shown = self.toasts.show(words.card(&signal), cx).await;
        let is_refused = matches!(shown, Err(ToastFault::Refused(_)));
        let is_shown = self.report(shown, cx);
        let now = Utc::now();
        if !is_shown {
            if is_refused {
                self.refused.insert(signal.tag, now + RETRY);
            } else {
                self.silent_until = Some(now + RETRY);
            }
            return;
        }
        match signal.pace {
            Pace::AtOnce => self.recent.push(now),
            Pace::Bundle => self.last_bundle = Some(now),
            Pace::Usual | Pace::Digest => {}
        }
        let (marks, services) = (signal.marks.clone(), self.services.clone());
        let written = cx
            .background_spawn(async move { marks.write(&services.work, now) })
            .await;
        if let Err(fault) = written {
            // A full disk must not make the same alert ring all the time.
            tracing::error!(%fault, "a notification will be shown again");
            self.silent_until = Some(now + UNWRITTEN);
        }
        self.shown.insert(
            signal.tag,
            Shown {
                target: signal.target,
                alerts: signal.marks.alerts,
                snooze: signal.snooze,
                code: signal.code,
            },
        );
    }

    fn withdraw_settled(&mut self, plan: &Plan, cx: &AsyncApp) {
        let settled: Vec<_> = self
            .shown
            .iter()
            .filter(|(_, shown)| !plan.standing.holds(&shown.target, &shown.alerts))
            .map(|(tag, _)| tag.clone())
            .collect();
        for tag in settled {
            self.shown.remove(&tag);
            self.toasts.withdraw(&tag, cx);
        }
    }

    fn update_window(&self, plan: &Plan, cx: &mut AsyncApp) {
        let state = cx.update(|cx| {
            self.session.update(cx, |session, cx| {
                session.note_first_alert(plan.has_rung, cx);
                session.forget_blindness(cx);
                TrayState {
                    open: session.attention.board.needs_me.len() + plan.unanswered,
                    accounts_not_read: accounts_not_read(session).len(),
                    language: rust_i18n::locale().to_string(),
                }
            })
        });
        let _closed = self.wishes.unbounded_send(Wish::Show(state));
    }

    /// Lets the window know whether alerts reach the user.
    fn report(&self, shown: Result<Way, ToastFault>, cx: &mut AsyncApp) -> bool {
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
