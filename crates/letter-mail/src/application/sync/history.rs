//! Reading everything the server has, newest first.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use chrono::Utc;
use letter_accounts::AccountId;

use super::{
    faults::is_unreadable,
    folder::{BODIES, FolderPass},
    health::HealthBook,
    ingest::{Ingest, LocalFolder},
    plan::{self, Need, Reading, Step},
    progress::ProgressReport,
    selection::{Selection, Task},
};
use crate::{
    domain::{error::MailError, folder::FolderId, message::ReadStage, placement::Origin},
    infrastructure::{
        imap::{DailyBudget, Depth, ImapConnection},
        storage::MailStore,
    },
};

/// What the next call will do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Advance {
    /// There is more. `is_rest`: only the oldest mail is left.
    More {
        is_rest: bool,
    },
    /// Enough was read for today.
    Paused,
    Done,
}

/// Old mail of one account. It keeps no position on disk: every step compares
/// the server with the store, so it goes on wherever it was interrupted.
pub(super) struct History {
    pub account: AccountId,
    pub store: Arc<MailStore>,
    pub ingest: Ingest,
    pub pass: Arc<FolderPass>,
    pub selection: Selection,
    pub progress: ProgressReport,
    pub book: Arc<HealthBook>,
    pub budget: DailyBudget,
    pub state: Position,
}

/// Where the reading stands.
pub(super) struct Position {
    steps: VecDeque<Step>,
    task: Option<Task>,
    /// Total and local number after the last comparison. A difference that
    /// the comparison could not remove is not looked at again every hour.
    settled: HashMap<FolderId, (u64, u64)>,
    /// Messages at once. It shrinks to find one that cannot be read.
    batch: usize,
    /// Excerpts need a description of the message that some servers garble.
    has_excerpts: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            steps: VecDeque::new(),
            task: None,
            settled: HashMap::new(),
            batch: usize::MAX,
            has_excerpts: true,
        }
    }
}

impl History {
    /// Whether something is left to read. Plans the steps when none are left.
    pub fn has_work(&mut self) -> Result<bool, MailError> {
        if self.state.task.is_some() || !self.state.steps.is_empty() {
            return Ok(true);
        }
        let now = Utc::now();
        let coverage = self.store.coverage(&self.account)?;
        let mut needs = Vec::new();
        for folder in self.store.folders(Some(&self.account))? {
            let covered = coverage.iter().find(|covered| covered.folder == folder.id);
            let Some((covered, need)) = covered.and_then(|c| Some((c, Need::of(c, now)?))) else {
                continue;
            };
            let numbers = (covered.remote.total, covered.local);
            let is_due_daily = need == Need::Comparison && covered.local == covered.remote.total;
            if !is_due_daily && self.state.settled.get(&folder.id) == Some(&numbers) {
                continue;
            }
            let local = LocalFolder {
                account: self.account.clone(),
                id: folder.id,
                role: folder.role,
            };
            needs.push((local, folder.remote_name, need));
        }
        self.state.steps = plan::steps(&needs);
        Ok(!self.state.steps.is_empty())
    }

    /// Whether enough was read for today. Then nothing has to be opened.
    pub fn is_paused(&mut self) -> bool {
        let pause = self.book.pause(self.budget);
        if let Some(until) = pause {
            self.progress.paused(until);
        }
        pause.is_some()
    }

    /// Reads one batch. After an error that ended the connection, the next
    /// call goes on with the same batch.
    pub async fn advance(&mut self, connection: &mut ImapConnection) -> Result<Advance, MailError> {
        loop {
            if self.is_paused() {
                return Ok(Advance::Paused);
            }
            if self.state.task.is_none() {
                let Some(step) = self.state.steps.pop_front() else {
                    return Ok(Advance::Done);
                };
                match self.selection.task(connection, &step).await {
                    Ok(task) => self.state.task = Some(task),
                    Err(MailError::Refused(reason)) => {
                        self.leave_out(&step, &reason)?;
                        continue;
                    }
                    Err(error) => {
                        self.state.steps.push_front(step);
                        return Err(error);
                    }
                }
            }
            let Some(task) = self.state.task.take() else {
                continue;
            };
            if task.uids.is_empty() {
                self.finish(&task.step)?;
                continue;
            }
            let step = task.step.clone();
            match self.go_on(connection, task).await {
                Err(MailError::Refused(reason)) => self.leave_out(&step, &reason)?,
                Ok(None) => {}
                Ok(Some(advance)) => return Ok(advance),
                Err(error) => return Err(error),
            }
        }
    }

    /// Reads the next batch of a task. `None` when it has to be laid out anew.
    async fn go_on(
        &mut self,
        connection: &mut ImapConnection,
        mut task: Task,
    ) -> Result<Option<Advance>, MailError> {
        match connection.stay_in(&task.step.remote_name).await {
            Ok(uid_validity) if uid_validity == task.uid_validity => {}
            // The numbers mean other messages now.
            Ok(_) => {
                self.state.steps.push_front(task.step);
                return Ok(None);
            }
            Err(error) => {
                self.state.task = Some(task);
                return Err(error);
            }
        }
        let depth = match task.step.reading.depth() {
            Depth::Text if !self.state.has_excerpts => Depth::Body,
            depth => depth,
        };
        let size = match depth {
            Depth::Headers => 200,
            Depth::Text => 50,
            Depth::Body => BODIES,
        };
        let start = task.uids.len().saturating_sub(size.min(self.state.batch));
        let batch = self.unfinished(&task, start)?;
        let read = self
            .ingest
            .read(
                connection,
                &task.step.folder,
                &batch,
                depth,
                Origin::History,
            )
            .await;
        match read {
            Ok(_) => {
                self.state.batch = usize::MAX;
                task.uids.truncate(start);
            }
            Err(error) => {
                if is_unreadable(&error) {
                    self.avoid(depth, &mut task, batch.len());
                }
                self.state.task = Some(task);
                return Err(error);
            }
        }
        let is_rest = task.step.reading == Reading::Rest;
        self.state.task = Some(task);
        if !batch.is_empty() {
            self.progress.stored()?;
        }
        Ok(Some(Advance::More { is_rest }))
    }

    /// The part of the batch that this step still has to read.
    fn unfinished(&self, task: &Task, start: usize) -> Result<Vec<u32>, MailError> {
        let batch = &task.uids[start..];
        if task.step.reading != Reading::Recent {
            return Ok(batch.to_vec());
        }
        let mut open = Vec::with_capacity(batch.len());
        for uid in batch {
            let id = self.store.id_of_uid(task.step.folder.id, *uid)?;
            let is_read = match id {
                Some(id) => self.store.message(id)?.state.stage >= ReadStage::Cut,
                None => false,
            };
            if !is_read {
                open.push(*uid);
            }
        }
        Ok(open)
    }

    /// Changes the question, so that one strange message cannot stop history.
    fn avoid(&mut self, depth: Depth, task: &mut Task, asked: usize) {
        if depth == Depth::Text {
            self.state.has_excerpts = false;
        } else if asked > 1 {
            self.state.batch = asked / 2;
        } else if let Some(uid) = task.uids.pop() {
            tracing::warn!(uid, "skipped a message whose answer cannot be read");
        }
    }

    fn finish(&mut self, step: &Step) -> Result<(), MailError> {
        if step.reading != Reading::Rest {
            return Ok(());
        }
        let coverage = self.pass.coverage(&self.account, step.folder.id)?;
        let mut counts = coverage.remote;
        counts.compared_at = Some(Utc::now());
        self.store.save_remote_counts(step.folder.id, &counts)?;
        self.state
            .settled
            .insert(step.folder.id, (counts.total, coverage.local));
        if coverage.local < counts.total {
            tracing::warn!(
                folder = step.remote_name,
                missing = counts.total - coverage.local,
                "messages on the server are missing here"
            );
        }
        let is_over = self.state.task.is_none() && self.state.steps.is_empty();
        self.progress.read(is_over)
    }

    /// Drops the steps of a folder that the server does not open. The pass
    /// over the folder records why.
    fn leave_out(&mut self, step: &Step, reason: &str) -> Result<(), MailError> {
        tracing::warn!(folder = step.remote_name, reason, "history was refused");
        self.state.task = None;
        let folder = step.folder.id;
        self.state.steps.retain(|other| other.folder.id != folder);
        let coverage = self.pass.coverage(&self.account, folder)?;
        let numbers = (coverage.remote.total, coverage.local);
        self.state.settled.insert(folder, numbers);
        Ok(())
    }
}
