//! Reading everything the server has, newest first.

use std::{collections::VecDeque, sync::Arc};

use chrono::Utc;
use letter_accounts::AccountId;

use super::{
    careful::CarefulReader,
    faults::is_unreadable,
    folder::{BODIES, FolderPass},
    health_book::HealthBook,
    ingest::LocalFolder,
    plan::{self, COMPARED_DAILY, MISMATCH_CHECKED, Need, Reading, Step},
    progress::ProgressReport,
    selection::{Selection, Task},
    settled::Settled,
    skipped::Skipped,
};
use crate::{
    application::off_thread::with_store,
    domain::{error::MailError, placement::Origin},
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
    pub careful: CarefulReader,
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
    settled: Settled,
    skipped: Skipped,
    /// Excerpts need a description of the message that some servers garble.
    has_excerpts: bool,
    /// Something was read since the last question about it.
    has_read: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            steps: VecDeque::new(),
            task: None,
            settled: Settled::default(),
            skipped: Skipped::default(),
            has_excerpts: true,
            has_read: false,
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
            if self.state.settled.holds(covered, now) {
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
        if needs.iter().any(|(.., need)| *need == Need::Everything) {
            // Said before anything is read, or the account looks complete.
            self.progress.read(false)?;
        }
        Ok(!self.state.steps.is_empty())
    }

    /// Tells the end when there is one. Other folders may have been listed
    /// while the last ones were read.
    fn is_over(&mut self) -> Result<bool, MailError> {
        let is_over = !self.has_work()?;
        if is_over {
            self.progress.read(true)?;
        }
        Ok(is_over)
    }

    /// Whether enough was read for today. Then nothing has to be opened.
    pub async fn is_paused(&mut self) -> bool {
        let pause = self.book.pause(self.budget).await;
        if let Some(until) = pause {
            self.progress.paused(until);
        }
        pause.is_some()
    }

    /// Reads one batch. After an error that ended the connection, the next
    /// call goes on with the same batch.
    pub async fn advance(&mut self, connection: &mut ImapConnection) -> Result<Advance, MailError> {
        loop {
            if self.is_paused().await {
                return Ok(Advance::Paused);
            }
            if self.pass.take_urgent() {
                // What was read of the old plan is here and is not read again.
                self.state.steps.clear();
                self.state.task = None;
            }
            if self.state.task.is_none() {
                let Some(step) = self.state.steps.pop_front() else {
                    if self.is_over()? {
                        return Ok(Advance::Done);
                    }
                    continue;
                };
                match self.selection.task(connection, &step).await {
                    Ok(mut task) => {
                        let (folder, validity) = (task.step.folder.id, task.uid_validity);
                        let skipped = &self.state.skipped;
                        task.uids
                            .retain(|uid| !skipped.holds(folder, validity, *uid));
                        self.state.task = Some(task);
                    }
                    Err(MailError::Refused(reason)) => {
                        self.leave_out(&step, &reason)?;
                        continue;
                    }
                    // It would be the same every time, and the folders behind
                    // it would wait for ever.
                    Err(error) if is_unreadable(&error) => {
                        self.leave_out(&step, &error.to_string())?;
                        self.is_over()?;
                        return Err(error);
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
                self.finish(&task.step).await?;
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
        let start = task.uids.len().saturating_sub(size);
        let batch = self.selection.unfinished(&task, start)?;
        // What is read already must not be taken for the one that cannot be.
        task.uids.truncate(start);
        task.uids.extend(&batch);
        let folder = &task.step.folder;
        let read = self
            .careful
            .read(connection, folder, &batch, (size, depth), Origin::History)
            .await;
        let share = match read {
            Ok(share) => share,
            Err(error) => {
                if depth == Depth::Text && is_unreadable(&error) {
                    self.state.has_excerpts = false;
                }
                self.state.task = Some(task);
                return Err(error);
            }
        };
        task.uids.truncate(task.uids.len() - share.done);
        for uid in share.unreadable {
            tracing::warn!(uid, "skipped a message that the server cannot deliver");
            self.state.skipped.insert(folder.id, task.uid_validity, uid);
        }
        let is_rest = task.step.reading == Reading::Rest;
        self.state.task = Some(task);
        if share.done > 0 {
            self.state.has_read = true;
            self.progress.stored()?;
        }
        Ok(Some(Advance::More { is_rest }))
    }

    /// Whether anything was read since the last call.
    pub fn take_success(&mut self) -> bool {
        std::mem::take(&mut self.state.has_read)
    }

    async fn finish(&mut self, step: &Step) -> Result<(), MailError> {
        if step.reading != Reading::Rest {
            return Ok(());
        }
        let coverage = self.pass.coverage(&self.account, step.folder.id)?;
        let mut counts = coverage.remote;
        counts.compared_at = Some(Utc::now());
        let folder = step.folder.id;
        with_store(&self.store, move |store| {
            store.save_remote_counts(folder, &counts)
        })
        .await?;
        self.state
            .settled
            .insert(&coverage, COMPARED_DAILY, Utc::now());
        if coverage.local < coverage.remote.total {
            tracing::warn!(
                folder = step.remote_name,
                missing = coverage.remote.total - coverage.local,
                "messages on the server are missing here"
            );
        }
        self.progress.read(false)
    }

    /// Drops the steps of a folder that the server does not open. The pass
    /// over the folder records why.
    fn leave_out(&mut self, step: &Step, reason: &str) -> Result<(), MailError> {
        tracing::warn!(folder = step.remote_name, reason, "history was refused");
        self.state.task = None;
        let folder = step.folder.id;
        self.state.steps.retain(|other| other.folder.id != folder);
        let coverage = self.pass.coverage(&self.account, folder)?;
        self.state
            .settled
            .insert(&coverage, MISMATCH_CHECKED, Utc::now());
        Ok(())
    }
}
