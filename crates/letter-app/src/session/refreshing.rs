//! Keeps the screen up to date while mail streams in.

use std::time::{Duration, Instant};

use gpui::{Context, Task};

use super::Session;

/// Lists are read again so often at most.
const REFRESHING: Duration = Duration::from_millis(1500);
/// Reading what is shown takes no more than one part in so many of the time.
const SHARE: u32 = 4;
/// But the screen is never older than that.
const OLDEST: Duration = Duration::from_secs(10);
/// Without a window only the number at the clock is seen. Alerts have a pulse
/// of their own.
const UNSEEN: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct Refreshing {
    waiting: Option<Task<()>>,
    last: Option<Instant>,
    /// How long the last reading of the board took.
    cost: Duration,
}

impl Refreshing {
    pub(super) fn note_cost(&mut self, started: Instant) {
        self.cost = started.elapsed();
    }

    fn pause(&self, is_seen: bool) -> Duration {
        if !is_seen {
            return UNSEEN;
        }
        (self.cost * SHARE).clamp(REFRESHING, OLDEST)
    }
}

impl Session {
    /// Reads what is on screen again, but not more often than it is worth
    /// while mail streams in.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.presence.has_missed |= self.presence.has_no_window;
        if self.sync_tasks.refreshing.waiting.is_some() {
            return;
        }
        let last = self.sync_tasks.refreshing.last;
        let pause = self
            .sync_tasks
            .refreshing
            .pause(!self.presence.has_no_window);
        let wait = last.map_or(Duration::ZERO, |last| pause.saturating_sub(last.elapsed()));
        self.sync_tasks.refreshing.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |session, cx| {
                session.sync_tasks.refreshing.waiting = None;
                if session.is_reading_store() {
                    // The answer on its way would be thrown away for the next.
                    session.sync_tasks.refreshing.last = Some(Instant::now());
                    return session.refresh(cx);
                }
                // The window may have closed since the change was told.
                if session.presence.has_no_window {
                    session.presence.has_missed = true;
                } else {
                    session.reload_by_itself(cx);
                }
                session.reload_board(cx);
                session.sync_tasks.refreshing.last = Some(Instant::now());
            })
            .ok();
        }));
    }

    /// Reads at once what changed while nobody looked.
    pub(super) fn catch_up(&mut self, cx: &mut Context<Self>) {
        self.sync_tasks.refreshing.waiting = None;
        self.load_now();
        self.reload(cx);
        self.reload_board(cx);
    }

    fn is_reading_store(&self) -> bool {
        let tasks = [&self.mail.reloading, &self.attention.reloading];
        let mut tasks = tasks.into_iter().flatten();
        tasks.any(|task| !task.is_ready())
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::workspace::tests::{open, settle};

    #[gpui::test]
    fn a_change_just_before_the_window_closed_is_read_when_one_opens(cx: &mut TestAppContext) {
        let (session, cx) = open(cx);
        settle(&session, cx);
        session.update(cx, |session, cx| {
            session.sync_tasks.refreshing.last = Some(Instant::now());
            session.refresh(cx);
            assert!(!session.presence.has_missed, "the window is there");
            session.lose_window();
        });
        cx.executor().advance_clock(OLDEST);
        settle(&session, cx);
        session.update(cx, |session, cx| {
            assert!(session.presence.has_missed);
            session.find_window(cx);
            assert!(!session.presence.has_missed);
        });
    }
}
