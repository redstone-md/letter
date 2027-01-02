use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use chrono::{DateTime, Utc};
use futures::{StreamExt, channel::mpsc, stream::select};
use gpui::Context;
use letter_accounts::{Account, AccountId};
use letter_mail::{AccountSync, Pace, SyncEvent, SyncObserver, SyncServices, SyncWake};
use rust_i18n::t;
use tokio::{sync::mpsc as errands, task::JoinHandle};

use super::{Session, refreshing::Refreshing};
use crate::app::{
    dispatch::DispatchEvent,
    presence::FileTrouble,
    triage::{COPIES, Caretaker, Crew, DeskEvent, Errand, Fault},
};

/// Events that come within this time are shown together.
const GATHERING: Duration = Duration::from_millis(200);

/// Everything that works in the background while Letter runs.
#[derive(Default)]
pub struct SyncTasks {
    accounts: HashMap<AccountId, SyncTask>,
    line: Option<Line>,
    pub(super) refreshing: Refreshing,
}

impl SyncTasks {
    /// The accounts that can be asked.
    pub(super) fn asked(&self) -> impl Iterator<Item = &AccountId> {
        self.accounts.keys()
    }
}

struct SyncTask {
    worker: JoinHandle<()>,
    wake: SyncWake,
}

impl Drop for SyncTask {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

/// How the background and the interface reach each other.
struct Line {
    synced: mpsc::UnboundedSender<SyncEvent>,
    errands: errands::UnboundedSender<Errand>,
}

/// Passes on what an account tells, without waiting.
struct Reporter(mpsc::UnboundedSender<SyncEvent>);

impl SyncObserver for Reporter {
    fn observe(&self, event: SyncEvent) {
        // The window may be closing; then nobody has to know.
        let _closed = self.0.unbounded_send(event);
    }
}

enum Event {
    Sync(SyncEvent),
    Desk(DeskEvent),
    Dispatch(DispatchEvent),
}

impl Session {
    /// Starts the caretaker of places and cases, once.
    pub(super) fn start_caretaker(&mut self, cx: &mut Context<Self>) {
        let (synced, sync_events) = mpsc::unbounded();
        let (told, desk_events) = mpsc::unbounded();
        let (errands, inbox) = errands::unbounded_channel();
        let services = &self.services;
        let crew = Crew {
            desk: services.desk.clone(),
            accounts: services.accounts.clone(),
            gateway: services.gateway.clone(),
            backup: services.is_online.then(|| services.backup.clone()),
            events: told,
            copies: COPIES,
        };
        services.runtime.spawn(Caretaker::new(crew, inbox).run());
        self.sync_tasks.line = Some(Line { synced, errands });
        let carried_events = self.start_couriers();
        let of_mail = select(sync_events.map(Event::Sync), desk_events.map(Event::Desk));
        let of_acts = carried_events.map(Event::Dispatch);
        let mut events = select(of_mail, of_acts).ready_chunks(1000);
        cx.spawn(async move |this, cx| {
            while let Some(events) = events.next().await {
                if this
                    .update(cx, |session, cx| session.hear(events, cx))
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(GATHERING).await;
            }
        })
        .detach();
    }

    /// Starts a worker for every account that has none yet.
    pub(super) fn start_sync(&mut self, cx: &mut Context<Self>) {
        self.tell_desk_of_accounts();
        if let Some(couriers) = &mut self.couriers {
            for account in &self.accounts {
                couriers.start(account);
            }
        }
        let services = &self.services;
        let Some(line) = self.sync_tasks.line.as_ref().filter(|_| services.is_online) else {
            return;
        };
        let shared = SyncServices {
            credentials: services.credentials.clone(),
            store: services.store.clone(),
            intake: services.desk.intake(),
            health: services.work.clone(),
            observer: Arc::new(Reporter(line.synced.clone())),
        };
        let mut begun = Vec::new();
        for account in &self.accounts {
            if self.sync_tasks.accounts.contains_key(&account.id) {
                continue;
            }
            let sync = AccountSync::new(account.clone(), shared.clone(), Pace::default());
            let task = SyncTask {
                wake: sync.wake(),
                worker: services.runtime.spawn(sync.run()),
            };
            self.sync_tasks.accounts.insert(account.id.clone(), task);
            begun.push(account.id.clone());
        }
        self.await_answers(begun, cx);
    }

    pub(super) fn stop_sync(&mut self, id: &AccountId) {
        self.sync_tasks.accounts.remove(id);
        if let Some(couriers) = &mut self.couriers {
            couriers.stop(id);
        }
        self.health.syncing.remove(id);
        self.forget_check(id);
    }

    /// Asks every worker to synchronise now.
    pub fn synchronize(&mut self, cx: &mut Context<Self>) {
        for task in self.sync_tasks.accounts.values() {
            task.wake.wake();
        }
        self.reload(cx);
    }

    /// Asks the worker of one account to synchronise now. False without one.
    pub fn synchronize_account(&self, id: &AccountId) -> bool {
        let task = self.sync_tasks.accounts.get(id);
        task.inspect(|task| task.wake.wake()).is_some()
    }

    /// Asks the caretaker for something.
    pub(super) fn send_for(&self, errand: Errand) {
        if let Some(line) = &self.sync_tasks.line {
            // It ends only together with the interface.
            let _closed = line.errands.send(errand);
        }
    }

    /// What the last run knew about the mailboxes, before any connection.
    pub(super) fn load_health(&mut self) {
        let now = self.health_time();
        let work = self.services.work.clone();
        if let Err(error) = self.health.load(&self.accounts, work.as_ref(), now) {
            self.report(Fault::from(error));
        }
    }

    /// The moment mailboxes are judged from. Nobody reads those of the demo, so
    /// time must not make them look forgotten.
    pub fn health_time(&self) -> DateTime<Utc> {
        if self.services.is_online {
            Utc::now()
        } else {
            self.attention.started_at
        }
    }

    fn hear(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        let now = self.health_time();
        let mut has_new_mail = false;
        let mut has_news = false;
        // The first pass over a mailbox ends only after hours of history. What
        // its server signs has to be known before, or no old ticket is found.
        let mut read_on = HashSet::new();
        for event in events {
            match event {
                Event::Sync(event) => {
                    has_news |= self.hear_sync(&event, now, cx);
                    match event {
                        SyncEvent::Changed { .. } => has_new_mail = true,
                        SyncEvent::Finished(account) => {
                            // What waited for the network or a new password.
                            if let Some(couriers) = &self.couriers {
                                couriers.call_for_jobs(&account);
                                couriers.call_for_drafts(&account);
                            }
                            read_on.insert(account);
                        }
                        SyncEvent::Progress { account, .. } => {
                            read_on.insert(account);
                        }
                        _ => {}
                    }
                }
                Event::Dispatch(event) => self.hear_dispatch(event, cx),
                Event::Desk(event) => match event {
                    DeskEvent::Changed => has_new_mail = true,
                    DeskEvent::MailLost => {
                        // The workers remember folders and numbers of the old
                        // file.
                        self.sync_tasks.accounts.clear();
                        self.start_sync(cx);
                        self.tell_trouble(FileTrouble::MailLost, cx);
                        has_new_mail = true;
                    }
                    DeskEvent::WorkDamaged(recovery) => {
                        let trouble = recovery.map_or(FileTrouble::WorkBroken, FileTrouble::from);
                        self.tell_trouble(trouble, cx);
                        has_new_mail = true;
                    }
                    DeskEvent::Stalled(unexamined) => {
                        self.presence.unexamined = unexamined;
                        has_news = true;
                    }
                    DeskEvent::Judging(left) => {
                        self.attention.judging.tell(left);
                        has_news = true;
                    }
                    DeskEvent::Learnt(account) => self.replace_account(*account),
                    DeskEvent::Minute => {
                        has_news |= self.health.refresh(now);
                        self.look_after(cx);
                        self.look_for_update(cx);
                    }
                    DeskEvent::WasClosed(since) => {
                        self.attention.closed_since = Some(since);
                        has_news = true;
                    }
                    DeskEvent::Balanced(balance) => {
                        has_news |= self.attention.balance != balance;
                        self.attention.balance = balance;
                    }
                    // Said once at the start; every minute would say it again.
                    DeskEvent::Failed(fault) if self.services.work.needed_program().is_some() => {
                        tracing::debug!(%fault, "cases cannot be changed");
                    }
                    DeskEvent::Failed(fault) => {
                        self.report(fault);
                        has_news = true;
                    }
                },
            }
        }
        for account in read_on {
            self.send_for(Errand::Synced(account));
        }
        if has_new_mail {
            self.refresh(cx);
        }
        if has_news {
            cx.notify();
        }
    }

    fn replace_account(&mut self, account: Account) {
        let known = self.accounts.iter_mut().find(|it| it.id == account.id);
        if let Some(known) = known {
            *known = account;
        }
    }

    /// Says once what is different about the files since the last start.
    pub(super) fn tell_of_changes(&mut self, cx: &mut Context<Self>) {
        let work = self.services.work.clone();
        if let Some(version) = work.needed_program() {
            let text = t!("notice.work_read_only", version = version);
            self.tell(text, cx);
        } else if let Some(recovery) = work.recovery() {
            self.tell_trouble(recovery.into(), cx);
        } else if self.settings.spam.move_automatically {
            self.change_settings(cx, |settings| settings.spam.move_automatically = false);
            self.inform(t!("notice.spam_stays"), cx);
        }
    }
}
