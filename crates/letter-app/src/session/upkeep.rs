//! What Letter looks after on its own: how full the mailboxes are, and the
//! copies of the data.

use std::{collections::HashMap, path::PathBuf};

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{AppContext as _, Context, Task};
use letter_accounts::AccountId;
use letter_mail::{HealthLog, MailboxSpace, SpaceLevel};
use letter_work::{FolderState, WorkCopy};

use super::Session;
use crate::app::services::Services;

/// Every mailbox is measured once an hour while it can be reached.
const FRESH: TimeDelta = TimeDelta::hours(24);

/// `Session::upkeep`.
#[derive(Default)]
pub struct UpkeepState {
    pub seen: Upkeep,
    reading: Option<Task<()>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Upkeep {
    /// Of the accounts that were measured lately.
    pub spaces: HashMap<AccountId, MailboxSpace>,
    /// Beside the data, the newest first.
    pub copies: Vec<WorkCopy>,
    /// `None` without a folder of the user.
    pub folder: Option<FolderCopies>,
}

/// The daily copies in the folder that the user chose.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderCopies {
    pub folder: PathBuf,
    pub state: FolderState,
    pub is_overdue: bool,
}

impl Upkeep {
    fn read(services: &Services, accounts: Vec<AccountId>, folder: Option<PathBuf>) -> Self {
        let now = Utc::now();
        let space = |id: AccountId| match services.work.space(&id) {
            Ok(space) => Some((id, space?)),
            Err(error) => {
                tracing::warn!(%error, "nobody knows how full a mailbox is");
                None
            }
        };
        let spaces = accounts.into_iter().filter_map(space);
        let copies = services.work.all_copies().unwrap_or_else(|error| {
            tracing::warn!(%error, "the copies cannot be listed");
            Vec::new()
        });
        let folder = folder.and_then(|folder| {
            let state = services.backup.folder_state(&folder);
            let state = state.inspect_err(|error| tracing::warn!(%error, "no state of the copies"));
            let state = state.ok()?;
            Some(FolderCopies {
                is_overdue: services.backup.is_overdue(&state, now),
                folder,
                state,
            })
        });
        Self {
            spaces: spaces
                .filter(|(_, space)| now - space.measured_at < FRESH)
                .collect(),
            copies,
            folder,
        }
    }
}

impl Session {
    /// Reads all of it again. The screen follows only when something changed.
    pub(super) fn look_after(&mut self, cx: &mut Context<Self>) {
        let services = self.services.clone();
        let accounts = self.accounts.iter().map(|account| account.id.clone());
        let accounts = accounts.collect();
        let folder = self.settings.data.copy_folder.clone();
        let reading = cx.background_spawn(async move { Upkeep::read(&services, accounts, folder) });
        // A newer look replaces the task and with it the older answer.
        self.upkeep.reading = Some(cx.spawn(async move |this, cx| {
            let seen = reading.await;
            this.update(cx, |session, cx| {
                if session.upkeep.seen != seen {
                    session.upkeep.seen = seen;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    pub fn space(&self, id: &AccountId) -> Option<&MailboxSpace> {
        self.upkeep.seen.spaces.get(id)
    }

    /// Mailboxes that soon take no new mail. One that is not read has a line
    /// of its own already.
    pub fn nearly_full(&self) -> impl Iterator<Item = &AccountId> {
        let ids = self.accounts.iter().map(|account| &account.id);
        ids.filter(|id| {
            let level = self.space(id).map(MailboxSpace::level);
            level == Some(SpaceLevel::NearlyFull) && self.health.is_read(id)
        })
    }

    /// The folder that got no copy for days, and when it got the last one.
    pub fn overdue_copy(&self) -> Option<(&FolderCopies, Option<DateTime<Utc>>)> {
        let folder = self.upkeep.seen.folder.as_ref()?;
        folder.is_overdue.then_some((folder, folder.state.last))
    }
}
