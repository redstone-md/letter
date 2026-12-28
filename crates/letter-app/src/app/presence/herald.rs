//! Looks at what has to be told and tells it, one look after another.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::{DateTime, TimeDelta, Utc};
use futures::{
    FutureExt as _, StreamExt as _,
    channel::mpsc::{self, UnboundedReceiver},
    select_biased,
};
use gpui::{AppContext as _, AsyncApp, Entity};
use letter_attention::{AlertId, MessageKey};

#[cfg(target_os = "macos")]
use super::gpui_toast::Toasts;
#[cfg(target_os = "linux")]
use super::linux_toast::Toasts;
#[cfg(windows)]
use super::windows_toast::Toasts;
use super::{
    ToastFault, TrayState, Way, Wish, Wishes,
    glance::{accounts_not_read, digest_counts, on_screen, was_read_since, words},
    look::{Glance, Look},
    plan::{Pace, Plan, Signal, Target},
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
/// A mail that is open for so long was seen.
const SEEN: Duration = Duration::from_secs(3);
/// Between two looks nothing longer happens while the computer is awake.
const ASLEEP: TimeDelta = TimeDelta::minutes(3);
/// Mailboxes that do not answer must not hold back an alert any longer.
const WAKING: TimeDelta = TimeDelta::minutes(2);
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
    session: Entity<Session>,
    pub(super) services: Arc<Services>,
    pub(super) wishes: Wishes,
    pub(super) toasts: Toasts,
    pub(super) shown: HashMap<String, Shown>,
    recent: Vec<DateTime<Utc>>,
    last_bundle: Option<DateTime<Utc>>,
    resumed_at: DateTime<Utc>,
    looked_at: DateTime<Utc>,
    /// The mail on the screen, and since when.
    reading: Option<(Vec<MessageKey>, Instant)>,
    refused_until: Option<DateTime<Utc>>,
}

impl Herald {
    pub fn new(session: Entity<Session>, wishes: Wishes, toasts: Toasts, cx: &AsyncApp) -> Self {
        let now = Utc::now();
        Self {
            services: cx.update(|cx| session.read(cx).services.clone()),
            session,
            wishes,
            toasts,
            shown: HashMap::new(),
            recent: Vec::new(),
            last_bundle: None,
            resumed_at: now,
            looked_at: now,
            reading: None,
            refused_until: None,
        }
    }

    /// Runs until the program ends.
    pub async fn run(mut self, mut errands: UnboundedReceiver<Errand>, cx: &mut AsyncApp) {
        loop {
            self.look(cx).await;
            let is_just_open = |(_, since): &(_, Instant)| since.elapsed() < SEEN;
            let pause = match &self.reading {
                Some(reading) if is_just_open(reading) => SEEN,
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
        if now - self.looked_at > ASLEEP {
            self.resumed_at = now;
        }
        self.looked_at = now;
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
                return;
            }
        };
        self.withdraw_settled(&plan, cx);
        self.update_window(&plan, cx);
        for signal in plan.signals {
            if self.refused_until.is_some_and(|until| now < until) {
                return;
            }
            if !self.tell(signal, &words, cx).await {
                self.refused_until = Some(now + RETRY);
                return;
            }
        }
    }

    /// Shows a signal and marks it as told afterwards. False when the desktop
    /// did not take it.
    async fn tell(&mut self, signal: Signal, words: &Words, cx: &mut AsyncApp) -> bool {
        let shown = self.toasts.show(words.card(&signal), cx).await;
        if !self.report(shown, cx) {
            return false;
        }
        let now = Utc::now();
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
            self.refused_until = Some(now + UNWRITTEN);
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
        true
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

    /// What the window knows at this moment, and how things are called.
    fn glance(&mut self, now: DateTime<Utc>, cx: &mut AsyncApp) -> (Glance, Words) {
        let (mut glance, words, open) = cx.update(|cx| {
            let is_active = cx.active_window().is_some();
            let session = self.session.read(cx);
            let is_waking =
                now - self.resumed_at < WAKING && !was_read_since(session, self.resumed_at);
            let glance = Glance {
                now,
                settings: session.settings.notifications.clone(),
                counts: digest_counts(session),
                not_read: accounts_not_read(session),
                attended: Vec::new(),
                resumed_at: self.resumed_at,
                is_waking,
            };
            let open = if is_active {
                on_screen(session)
            } else {
                Vec::new()
            };
            (glance, words(session, now), open)
        });
        if open.is_empty() {
            self.reading = None;
        } else if self.reading.as_ref().is_none_or(|(keys, _)| *keys != open) {
            self.reading = Some((open, Instant::now()));
        }
        if let Some((keys, since)) = &self.reading
            && since.elapsed() >= SEEN
        {
            glance.attended.clone_from(keys);
        }
        (glance, words)
    }
}
