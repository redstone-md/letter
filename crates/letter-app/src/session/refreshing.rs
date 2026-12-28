//! Keeps the screen up to date while mail streams in.

use std::time::{Duration, Instant};

use gpui::{Context, Task};

use super::Session;

/// Lists are read again so often at most.
const REFRESHING: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(super) struct Refreshing {
    waiting: Option<Task<()>>,
    last: Option<Instant>,
}

impl Session {
    /// Reads what is on screen again, but not more often than it is worth
    /// while mail streams in.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.sync_tasks.refreshing.waiting.is_some() {
            return;
        }
        let last = self.sync_tasks.refreshing.last;
        let wait = last.map_or(Duration::ZERO, |last| {
            REFRESHING.saturating_sub(last.elapsed())
        });
        self.sync_tasks.refreshing.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |session, cx| {
                session.sync_tasks.refreshing.waiting = None;
                if session.is_reading_store() {
                    // The answer on its way would be thrown away for the next.
                    session.sync_tasks.refreshing.last = Some(Instant::now());
                    return session.refresh(cx);
                }
                session.reload(cx);
                session.reload_board(cx);
                session.sync_tasks.refreshing.last = Some(Instant::now());
            })
            .ok();
        }));
    }

    fn is_reading_store(&self) -> bool {
        let tasks = [&self.mail.reloading, &self.attention.reloading];
        let mut tasks = tasks.into_iter().flatten();
        tasks.any(|task| !task.is_ready())
    }
}
