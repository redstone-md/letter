//! Looks at what has to be told and tells it, one look after another.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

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
    ToastFault, Wishes,
    look::Look,
    plan::{Pace, Signal, Target},
    reading::{Reading, SEEN},
    toast::Card,
    words::Words,
};
use crate::{
    app::{services::Services, triage::Fault},
    at_hand::FreshCode,
    session::Session,
};

/// Without news the clock alone may ask for something.
const PULSE: Duration = Duration::from_secs(30);
/// What several events change is looked at once.
const GATHERING: Duration = Duration::from_secs(2);
const LONGEST_GATHERING: Duration = Duration::from_secs(6);
/// Looking takes no more than one part in so many of the time.
const SHARE: u32 = 4;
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
    pub code: Option<FreshCode>,
    /// None of its mails was read when it was shown. Filters of a server may
    /// mark mail as read before anybody saw it, and that says nothing.
    pub was_unread: bool,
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
    /// Notifications that the desktop did not want, or that could not be
    /// marked, and when to try again.
    refused: HashMap<String, DateTime<Utc>>,
    /// The stores as they were read last, and the marks they had then.
    known: Option<((i64, i64), Look)>,
    /// The user was told of mail that nobody can examine.
    pub(super) has_told_unexamined: bool,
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
            known: None,
            has_told_unexamined: false,
        }
    }

    /// Runs until the program ends.
    pub async fn run(mut self, mut errands: UnboundedReceiver<Errand>, cx: &mut AsyncApp) {
        loop {
            let started = Instant::now();
            self.look(cx).await;
            // Many cases take long to read, and mail may stream in for hours.
            let gathering = (started.elapsed() * SHARE).clamp(GATHERING, LONGEST_GATHERING);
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
                        pause = cx.background_executor().timer(gathering).fuse();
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
        self.tell_unexamined(cx).await;
        self.tell_troubles(cx).await;
        self.tell_newer(cx).await;
        let (glance, words) = self.glance(now, cx);
        self.recent.retain(|at| now - *at < TimeDelta::hours(1));
        let (recent, last_bundle) = (self.recent.clone(), self.last_bundle);
        let services = self.services.clone();
        let known = self.known.take();
        let looking = cx.background_spawn(async move {
            let (store, work) = (&services.store, &services.work);
            // Asked before the stores are read, or a change in between is lost.
            let marks = (store.change_mark()?, work.change_mark()?);
            let mut look = match known {
                // Only time went by, which costs no reading.
                Some((then, look)) if then == marks => look.at(glance),
                _ => Look::take(glance, store, work)?,
            };
            look.recent = recent;
            look.last_bundle = last_bundle;
            let plan = look.plan();
            plan.settle(work, now)?;
            Ok::<_, Fault>((plan, (marks, look)))
        });
        let plan = match looking.await {
            Ok((plan, known)) => {
                self.known = Some(known);
                plan
            }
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
        let read = plan.read;
        self.refused.retain(|_, until| now < *until);
        for signal in plan.signals {
            if self.silent_until.is_some_and(|until| now < until) {
                return;
            }
            // One that the desktop does not want must not hold back the others.
            if !self.refused.contains_key(&signal.tag) {
                self.tell(signal, &read, &words, cx).await;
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
    async fn tell(
        &mut self,
        signal: Signal,
        read: &HashSet<AlertId>,
        words: &Words,
        cx: &mut AsyncApp,
    ) {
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
            if signal.pace == Pace::Digest {
                // Nothing urgent waits for a digest.
                self.refused.insert(signal.tag.clone(), now + UNWRITTEN);
            } else {
                self.silent_until = Some(now + UNWRITTEN);
            }
        }
        self.shown.insert(
            signal.tag,
            Shown {
                was_unread: !signal.marks.alerts.iter().any(|alert| read.contains(alert)),
                target: signal.target,
                alerts: signal.marks.alerts,
                snooze: signal.snooze,
                code: signal.code,
            },
        );
    }
}
