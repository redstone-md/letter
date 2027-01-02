//! A check of the mailboxes that somebody waits for: one that was asked for,
//! the first one of every worker, and the first one after a long sleep. What
//! workers do by themselves all day is none.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use gpui::{Context, Task};
use letter_accounts::AccountId;
use letter_mail::{FolderRole, SyncEvent};

use crate::{
    session::{Mailbox, Session, mailbox::LATELY},
    shared::patience::SILENCE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Its worker may still be busy with a reading that began before.
    Asked,
    Started,
    /// Also with a fault.
    Answered,
}

/// Empty when nobody waits. An inbox answers long before its history is read.
#[derive(Default)]
pub struct CheckRound {
    stages: HashMap<AccountId, Stage>,
    is_silent: bool,
    listening: Option<Task<()>>,
}

impl CheckRound {
    pub fn asked(&self) -> u64 {
        self.stages.len() as u64
    }

    pub fn answered(&self) -> u64 {
        self.asked() - self.stages.values().filter(|it| is_open(**it)).count() as u64
    }

    /// Nothing was heard of those that did not answer for a while.
    pub fn is_silent(&self) -> bool {
        self.is_silent
    }

    pub fn waits_for(&self, account: &AccountId) -> bool {
        self.stages.get(account).copied().is_some_and(is_open)
    }

    pub(in crate::session) fn ask(&mut self, accounts: impl IntoIterator<Item = AccountId>) {
        let asked = accounts.into_iter().map(|id| (id, Stage::Asked));
        self.stages.extend(asked);
    }

    fn forget(&mut self, account: &AccountId) -> bool {
        self.stages.remove(account).is_some()
    }

    /// Takes in what a worker tells, and what was known about its mailbox
    /// before that. True when somebody who waits heard something.
    fn hear(&mut self, event: &SyncEvent, mailbox: Option<&Mailbox>, now: DateTime<Utc>) -> bool {
        let account = event.account();
        let stage = self.stages.get(account).copied();
        let next = match (event, stage) {
            (SyncEvent::Started(_), None) if mailbox.is_some_and(|it| is_awaited(it, now)) => {
                Stage::Started
            }
            (SyncEvent::Started(_), Some(Stage::Asked)) => Stage::Started,
            (SyncEvent::Health(health), Some(stage))
                if health.role == FolderRole::Inbox && is_open(stage) =>
            {
                Stage::Answered
            }
            // It had no inbox to ask.
            (SyncEvent::Finished(_), Some(Stage::Started)) => Stage::Answered,
            (_, stage) => return stage.is_some_and(is_open),
        };
        self.stages.insert(account.clone(), next);
        true
    }

    fn end_if_answered(&mut self) {
        if !self.stages.values().copied().any(is_open) {
            *self = Self::default();
        }
    }
}

fn is_open(stage: Stage) -> bool {
    stage != Stage::Answered
}

/// Whether its next answer is news. One that fails is tried every few minutes.
fn is_awaited(mailbox: &Mailbox, now: DateTime<Utc>) -> bool {
    let is_old = mailbox.last_read().is_none_or(|at| now - at > LATELY);
    is_old && mailbox.failure().is_none()
}

impl Session {
    /// Asks all servers for somebody who waits for the answers.
    pub(crate) fn check_all(&mut self, cx: &mut Context<Self>) {
        self.synchronize(cx);
        let asked: Vec<_> = self.sync_tasks.asked().cloned().collect();
        self.await_answers(asked, cx);
    }

    /// Workers begin with a check of their own, and what the last run knew does
    /// not answer it, however fresh it is.
    pub(in crate::session) fn await_answers(
        &mut self,
        asked: impl IntoIterator<Item = AccountId>,
        cx: &mut Context<Self>,
    ) {
        self.check.ask(asked);
        self.listen(cx);
    }

    /// Whether what is known about a mailbox comes from the last run, and its
    /// first answer is on its way. Nobody should be told that it fails.
    pub fn is_asked_anew(&self, account: &AccountId) -> bool {
        let mailbox = self.health.mailbox(account);
        mailbox.is_some_and(|it| it.is_remembered)
            && self.check.waits_for(account)
            && !self.check.is_silent()
    }

    /// The same for one mailbox.
    pub fn check_account(&mut self, account: &AccountId, cx: &mut Context<Self>) {
        if self.synchronize_account(account) {
            self.await_answers([account.clone()], cx);
        }
    }

    /// Takes in what the worker of a mailbox tells. True when the screen has to
    /// follow.
    pub(crate) fn hear_sync(
        &mut self,
        event: &SyncEvent,
        now: DateTime<Utc>,
        cx: &mut Context<Self>,
    ) -> bool {
        let mailbox = self.health.mailbox(event.account());
        let is_heard = self.check.hear(event, mailbox, now);
        if is_heard {
            self.listen(cx);
        }
        self.health.hear(event, now) || is_heard
    }

    /// Nobody waits for a mailbox that is gone.
    pub(in crate::session) fn forget_check(&mut self, account: &AccountId) {
        if self.check.forget(account) {
            self.check.end_if_answered();
        }
    }

    /// Something was said, or asked. From now on silence counts anew.
    fn listen(&mut self, cx: &mut Context<Self>) {
        self.check.is_silent = false;
        self.check.listening = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SILENCE).await;
            this.update(cx, |session, cx| {
                session.check.is_silent = true;
                cx.notify();
            })
            .ok();
        }));
        self.check.end_if_answered();
        cx.notify();
    }
}
