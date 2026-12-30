//! Copies of undecided mail that stay whatever the server does (5.4).

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{KeptCopies, KeptCopy, Place, PortError};
use letter_mail::{
    FolderRole, ListCursor, MailScope, MailStore, MessageId, PendingMessage, ReadStage,
};
use letter_work::WorkStore;

/// Above this size only the beginning is kept, which has the text.
const LARGEST: usize = 25 * 1024 * 1024;
const BEGINNING: usize = 1024 * 1024;
/// So long after its item was settled a copy goes.
pub(super) const SETTLED_STAYS: TimeDelta = TimeDelta::days(30);
/// Providers empty spam and trash after this time.
pub const PROVIDER_EMPTIES: TimeDelta = TimeDelta::days(30);
/// Rows of a list that are read at once.
const PAGE: usize = 1000;

pub struct Keeper {
    pub(super) store: Arc<MailStore>,
    pub(super) work: Arc<WorkStore>,
}

impl Keeper {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> Self {
        Self { store, work }
    }

    /// Keeps or releases the copy of a message that is about to stand in
    /// `place`. The store still knows where it stood before.
    pub fn follow(
        &self,
        message: &PendingMessage,
        place: Place,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        if message.outgoing {
            return Ok(());
        }
        let key = &message.key;
        let before = self
            .store
            .place_of(message.id)
            .map_err(PortError::unavailable)?;
        if !place.outlives_server() {
            // Judging settled mail again must not put off its release.
            if before.outlives_server() && self.work.has(key)? {
                self.work.release_at(key, now + SETTLED_STAYS)?;
            }
            return Ok(());
        }
        if let Some(raw) = &message.raw {
            let is_whole = message.state.stage == ReadStage::Complete && raw.len() <= LARGEST;
            let end = if is_whole { raw.len() } else { BEGINNING };
            let source = raw.get(..end).unwrap_or(raw);
            return self.work.keep(&KeptCopy {
                key: key.clone(),
                source: source.to_vec(),
                is_complete: is_whole,
                server_deletes_at: server_deletes_at(message),
            });
        }
        if !before.outlives_server()
            && let Some(copy) = self.work.copy(key)?
        {
            // It is needed again, so its release is called off.
            self.work.keep(&copy)?;
        }
        Ok(())
    }

    /// Undecided messages of an account that have no copy yet, while the server
    /// still has them: open cases first, then the newest of each place. All of
    /// them are looked at, however old they are.
    pub fn missing(&self, account: &AccountId, limit: usize) -> Result<Missing, PortError> {
        let mut missing = Missing::default();
        for place in [Place::NeedsMe, Place::Later, Place::Unclear] {
            let scope = MailScope::Place {
                account: Some(account.clone()),
                place,
            };
            let mut below = None;
            loop {
                let rows = self.store.list_below(&scope, below, PAGE);
                let rows = rows.map_err(PortError::unavailable)?;
                for row in rows.iter().filter(|row| row.state.uid.is_some()) {
                    if !self.work.has(&row.key)? {
                        missing.count += 1;
                        if missing.first.len() < limit {
                            missing.first.push(row.id);
                        }
                    }
                }
                below = rows.last().map(ListCursor::below);
                if rows.len() < PAGE {
                    break;
                }
            }
        }
        Ok(missing)
    }

    pub fn clean_up(&self, now: DateTime<Utc>) -> Result<usize, PortError> {
        self.work.clean_up(now)
    }
}

/// Undecided mail without a copy.
#[derive(Debug, Default)]
pub struct Missing {
    pub first: Vec<MessageId>,
    pub count: usize,
}

fn server_deletes_at(message: &PendingMessage) -> Option<DateTime<Utc>> {
    let is_emptied = matches!(message.role, FolderRole::Spam | FolderRole::Trash);
    message
        .arrival
        .at
        .filter(|_| is_emptied)
        .and_then(|at| at.checked_add_signed(PROVIDER_EMPTIES))
}
