//! Everything that runs for one account.

use std::sync::Arc;

use chrono::Utc;
use letter_accounts::{Account, Credentials};
use tokio::{
    sync::{Mutex, MutexGuard},
    time::sleep,
};

use super::{
    careful::CarefulReader,
    clock::{after, rest_until},
    connections::Connections,
    faults::{is_local, is_login},
    folder::FolderPass,
    health_book::HealthBook,
    history::{Advance, History},
    ingest::Ingest,
    position::Position,
    progress::ProgressReport,
    schedule::Pace,
    selection::Selection,
    signals::{Signals, SyncWake},
    watcher::Watcher,
    worker::Worker,
};
use crate::{
    application::{
        intake::Intake,
        off_thread::off_thread,
        placer::Placer,
        ports::sync::{HealthLog, SyncEvent, SyncObserver},
    },
    domain::{
        error::MailError,
        health::{Failure, FailureKind, FolderHealth},
    },
    infrastructure::{
        imap::{DailyBudget, ImapConnection},
        storage::MailStore,
    },
};

/// What the synchronisation of an account needs from the program.
#[derive(Clone)]
pub struct SyncServices {
    pub credentials: Arc<Credentials>,
    pub store: Arc<MailStore>,
    pub intake: Arc<dyn Intake>,
    pub health: Arc<dyn HealthLog>,
    pub observer: Arc<dyn SyncObserver>,
}

/// Keeps one account in step with its server, by itself and for ever.
///
/// It uses three connections at most: one watches the inbox, one reads the
/// folders when they are due, one reads history and closes afterwards. When
/// the server allows less, one connection does all of it in turn.
pub struct AccountSync {
    connections: Arc<Connections>,
    signals: Arc<Signals>,
    pace: Arc<Pace>,
    health: Arc<dyn HealthLog>,
    watcher: Watcher,
    worker: Worker,
    history: Arc<Mutex<History>>,
    book: Arc<HealthBook>,
}

impl AccountSync {
    pub fn new(account: Account, services: SyncServices, pace: Pace) -> Self {
        let SyncServices {
            credentials,
            store,
            intake,
            health,
            observer,
        } = services;
        let id = account.id.clone();
        let ingest = Ingest::new(store.clone(), Placer::new(store.clone(), intake));
        let pass = FolderPass::new(store.clone(), ingest.clone(), observer.clone());
        let pass = Arc::new(pass);
        let book = HealthBook::new(id.clone(), health.clone(), observer.clone());
        let book = Arc::new(book);
        let history = Arc::new(Mutex::new(History {
            account: id.clone(),
            store: store.clone(),
            careful: CarefulReader::new(ingest),
            pass: pass.clone(),
            selection: Selection {
                store: store.clone(),
                pass: pass.clone(),
            },
            progress: ProgressReport {
                account: id,
                store: store.clone(),
                observer: observer.clone(),
                announced_pause: None,
            },
            book: book.clone(),
            budget: DailyBudget {
                bytes: pace.daily_bytes,
            },
            state: Position::default(),
        }));
        let connections = Arc::new(Connections {
            account,
            credentials,
            patience: pace.patience,
        });
        let signals = Arc::new(Signals::new(SyncWake::default()));
        let pace = Arc::new(pace);
        Self {
            watcher: Watcher {
                connections: connections.clone(),
                signals: signals.clone(),
                pace: pace.clone(),
            },
            worker: Worker {
                connections: connections.clone(),
                signals: signals.clone(),
                pace: pace.clone(),
                store,
                pass,
                book: book.clone(),
                observer,
                history: history.clone(),
            },
            connections,
            signals,
            pace,
            health,
            history,
            book,
        }
    }

    /// Asks this account to read its server now.
    pub fn wake(&self) -> SyncWake {
        self.signals.wake.clone()
    }

    /// Runs until the future is dropped. Dropping it closes all connections
    /// and leaves the store in a state from which the next run goes on.
    pub async fn run(self) {
        let account = &self.connections.account.id;
        let (health, id) = (self.health.clone(), account.clone());
        let folders = off_thread(move || health.folders(&id)).await;
        let never_read = |folders: &[FolderHealth]| folders.iter().all(|it| it.last_ok.is_none());
        if matches!(folders, Ok(Ok(folders)) if never_read(&folders)) {
            // Until the first answer the account is catching up, not lost.
            self.history.lock().await.begin();
        } else if let Err(error) = self.history.lock().await.has_work() {
            tracing::warn!(%error, "what is missing here cannot be told");
        }
        let tell_single = async {
            self.signals.became_single().await;
            let event = SyncEvent::SingleConnection(account.clone());
            self.worker.observer.observe(event);
        };
        tokio::join!(
            self.worker.run(),
            self.watcher.run(),
            self.read_history(),
            tell_single
        );
    }

    /// Reads history on a connection of its own, as long as the server allows
    /// one.
    async fn read_history(&self) {
        let mut failures = 0;
        let mut closed = ClosedAgain::default();
        while !self.signals.is_single() {
            self.signals.history.notified().await;
            let mut history = self.history.lock().await;
            let has_work = history.has_work();
            let is_idle = !has_work.unwrap_or_default() || history.is_paused().await;
            if self.signals.is_single() || is_idle {
                continue;
            }
            let Err(error) = self.read_all(&mut history).await else {
                (failures, closed) = (0, ClosedAgain::default());
                continue;
            };
            let kind = Failure::of(&error).kind;
            if history.take_success() {
                (failures, closed) = (0, ClosedAgain::default());
            }
            let is_hurried = history.careful.take_hurry();
            drop(history);
            tracing::debug!(%error, "history was interrupted");
            self.worker.store.heed(&error);
            if is_hurried {
                self.signals.history.notify_one();
                continue;
            }
            let is_line = matches!(kind, FailureKind::Offline | FailureKind::Timeout);
            let is_closed = is_line && closed.once_more(self.signals.answers());
            if is_line {
                // Shows whether the first connection still works.
                self.signals.call_inbox();
            }
            if is_closed || kind == FailureKind::TooManyConnections {
                self.signals.go_single();
            } else if is_login(&error) {
                self.signals.doubt_login();
            }
            rest_until(after(Utc::now(), self.pace.retry(failures))).await;
            failures = failures.saturating_add(1);
            // Once the account answers again, there is still something to do.
            if !is_login(&error) {
                self.signals.history.notify_one();
            }
        }
    }

    async fn read_all(&self, history: &mut MutexGuard<'_, History>) -> Result<(), MailError> {
        let mut connection = self.connections.open().await?;
        let read = self.read_steps(history, &mut connection).await;
        self.book.add_traffic(connection.take_traffic()).await;
        if read.as_ref().err().is_none_or(is_local) {
            connection.close().await;
        }
        read
    }

    async fn read_steps(
        &self,
        history: &mut History,
        connection: &mut ImapConnection,
    ) -> Result<(), MailError> {
        while !self.signals.is_single() {
            let advanced = history.advance(connection).await?;
            self.book.add_traffic(connection.take_traffic()).await;
            match advanced {
                Advance::Done | Advance::Paused => break,
                Advance::More { is_rest: false } => {}
                // The oldest mail is in no hurry; other accounts are.
                Advance::More { is_rest: true } => sleep(self.pace.breather).await,
            }
        }
        Ok(())
    }
}

/// Further connections that ended one after another before they were of any use.
#[derive(Debug, Default)]
struct ClosedAgain {
    times: u32,
    /// Answers of the first connection until then.
    answers: u64,
}

impl ClosedAgain {
    /// So many of them are no accident any more.
    const RULE: u32 = 3;

    /// Whether the server closes every further connection. Some do so without
    /// a word. When the first one was not answered meanwhile either, the server
    /// is away and proves nothing.
    fn once_more(&mut self, answers: u64) -> bool {
        let does_serve = answers > self.answers;
        self.times = if does_serve { self.times + 1 } else { 1 };
        self.answers = answers;
        self.times >= Self::RULE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_that_is_away_does_not_look_like_one_that_closes_connections() {
        let mut closed = ClosedAgain::default();
        // Nothing is answered at all.
        assert!((0..9).all(|_| !closed.once_more(4)));
        // The first connection goes on and the others end.
        assert_eq!(
            [5, 6, 7].map(|answers| closed.once_more(answers)),
            [false, true, true]
        );
    }
}
