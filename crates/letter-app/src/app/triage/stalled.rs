//! Mail that was stored but could not be examined, and when it is tried again.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use letter_mail::MessageId;
use tokio::{sync::Notify, time::Instant};

/// How long to wait after each failure. The last one is repeated.
const DELAYS: [Duration; 3] = [
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
];
/// After this time the user hears of mail that nobody could examine.
const PATIENCE: Duration = Duration::from_secs(120);

/// It lives in memory only: when it is needed, writing is what fails. A new
/// start finds the same mail by its missing analysis.
#[derive(Default)]
pub struct Stalled {
    messages: Mutex<HashMap<MessageId, Trouble>>,
    arrived: Notify,
}

#[derive(Debug, Clone, Copy)]
struct Trouble {
    since: Instant,
    next_try: Instant,
    failures: usize,
    is_tried: bool,
}

impl Stalled {
    pub fn add(&self, id: MessageId) {
        let now = Instant::now();
        let mut messages = self.messages();
        let trouble = messages.entry(id).or_insert(Trouble {
            since: now,
            next_try: now,
            failures: 0,
            is_tried: true,
        });
        if trouble.is_tried {
            trouble.is_tried = false;
            trouble.next_try = now + DELAYS[trouble.failures.min(DELAYS.len() - 1)];
            trouble.failures += 1;
            self.arrived.notify_one();
        }
    }

    /// Those whose turn has come. Whoever takes them calls `tried` afterwards.
    pub fn due(&self) -> Vec<MessageId> {
        let now = Instant::now();
        let mut messages = self.messages();
        let due = messages
            .iter_mut()
            .filter(|(_, trouble)| trouble.next_try <= now);
        due.map(|(id, trouble)| {
            trouble.is_tried = true;
            *id
        })
        .collect()
    }

    /// Forgets those that did not fail again. True when there were any.
    pub fn tried(&self) -> bool {
        let mut messages = self.messages();
        let before = messages.len();
        messages.retain(|_, trouble| !trouble.is_tried);
        messages.len() < before
    }

    /// How many could not be examined for so long that the user has to know.
    pub fn overdue(&self) -> usize {
        let now = Instant::now();
        let messages = self.messages();
        messages
            .values()
            .filter(|trouble| now - trouble.since >= PATIENCE)
            .count()
    }

    /// Ends when a message may be tried again.
    pub async fn wait(&self) {
        loop {
            let next = self.messages().values().map(|it| it.next_try).min();
            match next {
                Some(next) if next <= Instant::now() => return,
                Some(next) => tokio::select! {
                    () = tokio::time::sleep_until(next) => return,
                    () = self.arrived.notified() => {}
                },
                None => self.arrived.notified().await,
            }
        }
    }

    fn messages(&self) -> MutexGuard<'_, HashMap<MessageId, Trouble>> {
        self.messages.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn failed_mail_is_tried_soon_and_told_after_two_minutes() {
        let stalled = Stalled::default();
        let start = Instant::now();
        stalled.add(MessageId(7));
        stalled.add(MessageId(7));
        let mut tries = Vec::new();
        for _ in 0..4 {
            stalled.wait().await;
            assert_eq!(stalled.due(), [MessageId(7)]);
            tries.push((Instant::now() - start).as_secs());
            stalled.add(MessageId(7));
            stalled.tried();
        }
        assert_eq!(tries, [10, 40, 100, 160]);
        assert_eq!(stalled.overdue(), 1);

        stalled.wait().await;
        stalled.due();
        stalled.tried();
        assert_eq!(stalled.overdue(), 0);
        assert!(stalled.due().is_empty());
    }
}
