//! Carries out one step on the server.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use letter_core::MessageKey;

use super::desk::Desk;
use crate::{
    application::{
        off_thread::{off_thread, with_store},
        ports::jobs::JobLog,
    },
    domain::{
        error::MailError,
        health::FailureKind,
        job::{Build, Departure, ItemOutcome, Step, StepAction, StepResult, StepState},
    },
    infrastructure::{
        imap::{Command, Copied, FlagsByUid, ImapConnection, Sought},
        storage::MailStore,
    },
};

/// So many refusals in a row mean that everything is refused.
const REFUSED_IN_A_ROW: u32 = 20;

/// What came out of a step.
#[derive(Debug)]
pub(super) struct Report {
    pub result: StepResult,
    /// Seen and flagged as they are on the server now, for each item; `None`
    /// when nobody asked or the message was not found.
    pub flags: Vec<Option<(bool, bool)>>,
    /// Which items had their outcome before the step went out.
    pub known_before: Vec<bool>,
}

/// A step with what is known about its messages so far.
pub(super) struct Work<'a> {
    pub store: &'a Arc<MailStore>,
    log: &'a Arc<dyn JobLog>,
    pub connection: &'a mut ImapConnection,
    pub step: &'a Step,
    /// Where the message is in the folder of the step, for each item.
    pub uids: Vec<Option<u32>>,
    pub flags: FlagsByUid,
    pub outcomes: Vec<(ItemOutcome, Option<u32>)>,
    pub uid_validity_after: Option<u32>,
    /// What the server said when it refused.
    pub refusal: Option<String>,
}

impl<'a> Work<'a> {
    /// Fails only when the step has to be tried again. Whatever the server
    /// refuses for good is told in the report.
    pub async fn carry_out(
        desk: &'a Desk,
        connection: &'a mut ImapConnection,
        step: &'a Step,
    ) -> Result<Report, MailError> {
        let items = &step.content.items;
        let mut work = Self {
            store: &desk.local.store,
            log: &desk.log,
            connection,
            step,
            uids: vec![None; items.len()],
            flags: FlagsByUid::new(),
            outcomes: items.iter().map(|item| (item.outcome, None)).collect(),
            uid_validity_after: None,
            refusal: None,
        };
        if let Err(error) = work.run().await {
            work.refusal = Some(refusal(error)?);
            for (outcome, _) in &mut work.outcomes {
                if *outcome == ItemOutcome::Waiting {
                    *outcome = ItemOutcome::Refused;
                }
            }
        }
        Ok(work.report())
    }

    async fn run(&mut self) -> Result<(), MailError> {
        self.look().await?;
        match &self.step.content.action {
            StepAction::Mark { flag, on } => self.mark(*flag, *on).await,
            StepAction::Label { name, on } => self.label(name, *on).await,
            StepAction::Move { to } => self.bring(to).await,
            StepAction::Delete => self.erase().await,
        }
    }

    /// Opens the folder and finds the messages in it.
    async fn look(&mut self) -> Result<(), MailError> {
        let content = &self.step.content;
        let uid_validity = self.connection.select(&content.folder).await?;
        let is_same = uid_validity.unwrap_or_default() == content.uid_validity;
        let mut unnumbered = Vec::new();
        for at in self.waiting() {
            match content.items[at].uid.filter(|_| is_same) {
                Some(uid) => self.uids[at] = Some(uid),
                None => unnumbered.push(at),
            }
        }
        if !unnumbered.is_empty() {
            let mut found = self.find(&unnumbered).await?;
            let taken: HashSet<u32> = self.uids.iter().flatten().copied().collect();
            let mut alike = HashMap::<&MessageKey, Vec<usize>>::new();
            for at in unnumbered {
                alike.entry(&content.items[at].key).or_default().push(at);
            }
            for (key, items) in alike {
                let mut uids = found.remove(key).unwrap_or_default();
                uids.retain(|uid| !taken.contains(uid));
                // Several that are all meant need not be told apart.
                if uids.len() > items.len() {
                    for at in items {
                        self.outcomes[at].0 = ItemOutcome::Ambiguous;
                    }
                    continue;
                }
                for (at, uid) in items.into_iter().zip(uids) {
                    self.uids[at] = Some(uid);
                }
            }
        }
        let uids: Vec<u32> = self.uids.iter().flatten().copied().collect();
        self.flags = self.ask_flags(&uids).await?;
        for uid in &mut self.uids {
            *uid = uid.filter(|uid| self.flags.contains_key(uid));
        }
        self.uid_validity_after = uid_validity;
        Ok(())
    }

    /// Looks for messages in the folder that is open.
    pub async fn find(
        &mut self,
        items: &[usize],
    ) -> Result<HashMap<MessageKey, Vec<u32>>, MailError> {
        self.find_built(items, HashMap::new()).await
    }

    /// Has to be called before the first command that changes something, so
    /// that a later try knows what this one may have done.
    pub async fn depart(&mut self, departure: Departure) -> Result<(), MailError> {
        if self.step.went_out {
            return Ok(());
        }
        let (log, step) = (self.log.clone(), self.step.id);
        off_thread(move || log.depart(step, &departure)).await??;
        Ok(())
    }

    /// `find` that knows size and arrival of these messages, for those that
    /// have no Message-ID.
    pub async fn find_built(
        &mut self,
        items: &[usize],
        builds: HashMap<MessageKey, Build>,
    ) -> Result<HashMap<MessageKey, Vec<u32>>, MailError> {
        let content = &self.step.content;
        let keys: HashMap<MessageKey, Option<Build>> = items
            .iter()
            .map(|at| {
                let item = &content.items[*at];
                let build = builds.get(&item.key).copied().or(item.build);
                (item.key.clone(), build)
            })
            .collect();
        let sought = with_store(self.store, move |store| {
            let mut sought = Vec::with_capacity(keys.len());
            for (key, build) in keys {
                let rfc_id = store.rfc_id(&key)?.unwrap_or_default();
                sought.push(Sought { key, rfc_id, build });
            }
            Ok(sought)
        })
        .await?;
        self.connection.twins(&sought).await
    }

    pub async fn ask_flags(&mut self, uids: &[u32]) -> Result<FlagsByUid, MailError> {
        if uids.is_empty() {
            return Ok(FlagsByUid::new());
        }
        self.connection.flags_of(uids).await
    }

    /// Runs a command for many messages. When the server refuses, smaller
    /// shares find out which ones it means; those are returned.
    pub async fn in_shares(
        &mut self,
        command: Command<'_>,
        uids: Vec<u32>,
    ) -> Result<(Vec<u32>, Copied), MailError> {
        let (mut refused, mut copied) = (Vec::new(), Copied::default());
        let mut in_a_row = 0;
        let mut open = vec![uids];
        while let Some(mut share) = open.pop() {
            match self.connection.change(command, &share).await {
                Ok(told) => {
                    copied.extend(told);
                    in_a_row = 0;
                    continue;
                }
                Err(error) => self.refusal = Some(refusal(error)?),
            }
            in_a_row += 1;
            if share.len() < 2 || in_a_row >= REFUSED_IN_A_ROW {
                refused.extend(share);
            } else {
                let rest = share.split_off(share.len() / 2);
                open.extend([rest, share]);
            }
        }
        Ok((refused, copied))
    }

    pub fn waiting(&self) -> Vec<usize> {
        let is_open = |at: &usize| self.outcomes[*at].0 == ItemOutcome::Waiting;
        (0..self.outcomes.len()).filter(is_open).collect()
    }

    /// Open items whose message is in the folder.
    pub fn found(&self) -> Vec<(usize, u32)> {
        let waiting = self.waiting().into_iter();
        waiting
            .filter_map(|at| Some((at, self.uids[at]?)))
            .collect()
    }

    /// Open items whose message is not there.
    pub fn missing(&self) -> Vec<usize> {
        let mut waiting = self.waiting();
        waiting.retain(|at| self.uids[*at].is_none());
        waiting
    }

    /// A message that had a number and lost it is gone. One without could not
    /// be told from others, or from none.
    pub fn give_up_missing(&mut self, gone: ItemOutcome) {
        for at in self.missing() {
            self.outcomes[at].0 = match self.step.content.items[at].uid {
                Some(_) => gone,
                None => ItemOutcome::Ambiguous,
            };
        }
    }

    /// The outcome for a message that is already as it should be: an earlier
    /// try did it, or somebody else.
    pub fn done_before(&self) -> ItemOutcome {
        if self.step.went_out {
            ItemOutcome::Done
        } else {
            ItemOutcome::ChangedElsewhere
        }
    }

    fn report(self) -> Report {
        let has = |sought: ItemOutcome| self.outcomes.iter().any(|(outcome, _)| *outcome == sought);
        let is_failed = has(ItemOutcome::Refused) && !has(ItemOutcome::Done);
        let flag = |uid: &Option<u32>| uid.and_then(|uid| self.flags.get(&uid).copied());
        let items = self.step.content.items.iter();
        Report {
            known_before: items.map(|item| !item.is_waiting()).collect(),
            flags: self.uids.iter().map(flag).collect(),
            result: StepResult {
                state: if is_failed {
                    StepState::Failed
                } else {
                    StepState::Done
                },
                uid_validity_after: self.uid_validity_after,
                error: self.refusal,
                items: self.outcomes,
            },
        }
    }
}

/// The words of a refusal that no later try will change. Any other error is
/// returned as it is.
pub(super) fn refusal(error: MailError) -> Result<String, MailError> {
    match error {
        MailError::Refused(reason)
        | MailError::UnknownFolder(reason)
        | MailError::Busy {
            kind: FailureKind::MailboxFull,
            reason,
        } => Ok(reason),
        other => Err(other),
    }
}
