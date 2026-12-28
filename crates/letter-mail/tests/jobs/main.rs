//! What a job does on this computer before a server hears of it.

use std::{
    collections::HashMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{Arrival, MessageContent};
use letter_mail::{
    Address, FolderId, FolderRole, IncomingMessage, JobLog, JobOrigin, JobState, Jobs, MailChange,
    MailError, MailScope, MailStore, MessageId, MessageState, StepAction, StepState,
};
use letter_work::WorkStore;

struct Desk {
    store: Arc<MailStore>,
    log: Arc<WorkStore>,
    jobs: Jobs,
    account: AccountId,
    inbox: FolderId,
}

impl Desk {
    fn new(store: MailStore, log: WorkStore) -> Self {
        let (store, log) = (Arc::new(store), Arc::new(log));
        let account = AccountId::from_address("ops@example.com");
        let folder = |name, role| {
            store
                .save_folder(&account, name, name, role)
                .expect("a folder")
        };
        let inbox = folder("INBOX", FolderRole::Inbox);
        folder("Archive", FolderRole::Archive);
        folder("Trash", FolderRole::Trash);
        store.renew_uid_validity(inbox, 7).expect("a numbering");
        Self {
            jobs: Jobs::new(store.clone(), log.clone()),
            store,
            log,
            account,
            inbox,
        }
    }

    fn in_memory() -> Self {
        Self::new(
            MailStore::in_memory().expect("a store"),
            WorkStore::in_memory().expect("a log"),
        )
    }

    fn on_disk(folder: &Path) -> Self {
        let log = WorkStore::open(&folder.join("work.db"), &folder.join("copies"));
        Self::new(
            MailStore::open(&folder.join("mail.db")).expect("a store"),
            log.expect("a log"),
        )
    }

    /// Every third one is read and every fifth has a star.
    fn fill(&self, count: u32) -> Vec<MessageId> {
        (1..=count)
            .map(|uid| self.put(self.inbox, uid, None).expect("a new message"))
            .collect()
    }

    fn put(&self, folder: FolderId, uid: u32, gmail_id: Option<u64>) -> Option<MessageId> {
        let name = format!("{uid}@example.net");
        let message = IncomingMessage {
            rfc_id: name.clone(),
            sent_at: Utc::now() - TimeDelta::minutes(uid.into()),
            arrival: Arrival::default(),
            body: format!("Notice {uid}"),
            html: None,
            content: MessageContent {
                message_id: Some(name),
                from: vec![Address::new("Host Nord", "abuse@example.net")],
                subject: format!("Notice {uid}"),
                ..MessageContent::default()
            },
        };
        let state = MessageState {
            uid: Some(uid),
            gmail_id,
            seen: uid.is_multiple_of(3),
            flagged: uid.is_multiple_of(5),
            ..MessageState::default()
        };
        self.store
            .insert_message(&self.account, folder, &message, state)
            .expect("a store")
    }

    fn begin(&self, change: MailChange, ids: &[MessageId]) -> letter_mail::JobId {
        let begun = self.jobs.begin(JobOrigin::You, change, ids, "", None);
        begun.expect("a job")
    }

    /// Uid, seen and star of every message of a folder.
    fn rows(&self, role: FolderRole) -> Vec<(Option<u32>, bool, bool)> {
        let scope = MailScope::Role {
            account: Some(self.account.clone()),
            role,
        };
        let mut rows: Vec<_> = self
            .store
            .list(&scope, usize::MAX >> 1)
            .expect("a list")
            .iter()
            .map(|row| (row.state.uid, row.state.seen, row.state.flagged))
            .collect();
        rows.sort_unstable();
        rows
    }
}

#[test]
fn a_change_shows_at_once_and_a_synchronisation_does_not_take_it_back() {
    let desk = Desk::in_memory();
    let ids = desk.fill(6);
    let before = desk.rows(FolderRole::Inbox);
    let read = desk.begin(MailChange::Seen(true), &ids[..4]);
    let moved = desk.begin(MailChange::Move(FolderRole::Archive), &ids[..2]);

    // The server has not heard of anything yet and lists all as it was.
    let known = desk.store.known_uids(desk.inbox).expect("numbers");
    assert_eq!(known, [1, 2, 3, 4, 5, 6], "none of them is read once more");
    let there: HashMap<u32, (bool, bool)> = before
        .iter()
        .filter_map(|(uid, seen, flagged)| Some(((*uid)?, (*seen, *flagged))))
        .collect();
    let reconcile = || {
        let done = desk.store.reconcile_flags(desk.inbox, &known, &there);
        done.expect("a comparison");
    };
    reconcile();
    assert_eq!(desk.rows(FolderRole::Archive).len(), 2);
    let inbox = desk.rows(FolderRole::Inbox);
    assert_eq!(inbox.len(), 4);
    assert!(inbox[..2].iter().all(|(_, seen, _)| *seen));

    // Nothing went out, so both go without a trace, and every message is as
    // it was, not simply unread.
    for job in [moved, read] {
        assert_eq!(desk.jobs.undo(job).expect("an undo"), job);
        let job = desk.log.job(job).expect("a look").expect("a job");
        assert_eq!(job.state, JobState::Cancelled);
    }
    assert_eq!(desk.rows(FolderRole::Inbox), before);
    assert!(desk.rows(FolderRole::Archive).is_empty());
    assert_eq!(desk.log.next_at(&desk.account).expect("a look"), None);

    // From now on the server has the word again.
    let elsewhere = there.keys().map(|uid| (*uid, (true, true))).collect();
    let done = desk.store.reconcile_flags(desk.inbox, &known, &elsewhere);
    done.expect("a comparison");
    assert!(
        desk.rows(FolderRole::Inbox)
            .iter()
            .all(|row| row.1 && row.2)
    );
}

#[test]
fn a_letter_key_is_held_and_only_the_user_deletes_for_ever() {
    let desk = Desk::in_memory();
    let ids = desk.fill(2);
    let until = Utc::now() + Jobs::KEY_HOLD;
    let archive = MailChange::Move(FolderRole::Archive);
    let held = desk
        .jobs
        .begin(JobOrigin::You, archive, &ids[..1], "", Some(until));
    held.expect("a job");
    let next = desk.log.next_at(&desk.account).expect("a look");
    assert_eq!(
        next.expect("a time").timestamp_millis(),
        until.timestamp_millis()
    );
    assert_eq!(
        desk.log.take(&desk.account, Utc::now()).expect("a look"),
        None
    );

    for origin in [JobOrigin::Letter, JobOrigin::Module, JobOrigin::Program] {
        let refused = desk.jobs.begin(origin, MailChange::Delete, &ids, "", None);
        assert!(matches!(refused, Err(MailError::OnlyByUser)), "{refused:?}");
    }
    let deleted = desk.begin(MailChange::Delete, &ids[1..]);
    assert!(desk.rows(FolderRole::Inbox).is_empty());
    let undone = desk.jobs.undo(deleted);
    assert!(matches!(undone, Err(MailError::NotUndoable)), "{undone:?}");
}

#[test]
fn what_the_program_wrote_down_before_it_ended_is_made_good_at_the_start() {
    let folder = tempfile::tempdir().expect("a folder");
    let desk = Desk::on_disk(folder.path());
    let ids = desk.fill(3);
    let before = desk.rows(FolderRole::Inbox);
    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    let sent = desk.log.take(&desk.account, Utc::now()).expect("a look");
    assert_eq!(sent.expect("a step").attempts, 1);
    drop(desk);

    // The mail was read again from the server meanwhile.
    std::fs::remove_file(folder.path().join("mail.db")).expect("a loss");
    let desk = Desk::on_disk(folder.path());
    desk.fill(3);
    assert_eq!(desk.rows(FolderRole::Inbox), before);
    desk.jobs.after_restart().expect("a start");
    assert!(desk.rows(FolderRole::Inbox).is_empty());
    assert_eq!(
        desk.store.known_uids(desk.inbox).expect("numbers"),
        [1, 2, 3]
    );
    let steps = desk.log.steps(job).expect("a look");
    assert_eq!((steps[0].state, steps[0].attempts), (StepState::Waiting, 1));
    // It may have reached the server, so the way back is a job of its own.
    assert_ne!(desk.jobs.undo(job).expect("an undo"), job);
    assert_eq!(desk.rows(FolderRole::Inbox).len(), 3);
}

#[test]
fn gmail_archives_by_taking_the_label_of_the_inbox_off() {
    let desk = Desk::in_memory();
    let all = "[Gmail]/All Mail";
    let saved = desk
        .store
        .save_folder(&desk.account, all, all, FolderRole::Other);
    let all_mail = saved.expect("a folder");
    let id = desk.put(desk.inbox, 1, Some(77)).expect("a new message");
    let hidden = desk.put(desk.inbox, 2, Some(78)).expect("a new message");
    let copy = desk.put(all_mail, 1, Some(77)).expect("its copy");
    let before = desk.rows(FolderRole::Inbox);

    let archive = MailChange::Move(FolderRole::Archive);
    let job = desk.begin(archive, &[id, copy, hidden]);
    let steps = desk.log.steps(job).expect("a look");
    let actions: Vec<_> = steps
        .iter()
        .map(|step| (step.content.folder.as_str(), &step.content.action))
        .collect();
    let off = StepAction::Label {
        name: "\\Inbox".into(),
        on: false,
    };
    // The copy of the second one was not read yet.
    let there = StepAction::Move { to: all.into() };
    assert_eq!(actions, [(all, &off), ("INBOX", &there)]);
    assert!(steps.iter().all(|step| step.content.items.len() == 1));
    assert!(desk.rows(FolderRole::Inbox).is_empty());
    assert_eq!(desk.store.known_uids(desk.inbox).expect("numbers"), [1, 2]);

    assert!(desk.jobs.cancel(job).expect("an end"));
    assert_eq!(desk.rows(FolderRole::Inbox), before);
}

/// Specification, 10: the lists change at once.
#[test]
#[ignore = "takes a minute or more to fill the store"]
fn thirty_seven_thousand_messages_are_marked_and_restored_exactly() {
    const MESSAGES: u32 = 37_000;
    let folder = tempfile::tempdir().expect("a folder");
    let desk = Desk::on_disk(folder.path());
    let ids = desk.fill(MESSAGES);
    let before = desk.rows(FolderRole::Inbox);

    let start = Instant::now();
    let job = desk.begin(MailChange::Seen(true), &ids);
    let took = start.elapsed();
    eprintln!("{MESSAGES} marked in {took:?}");
    // A generous limit for a build without optimisation on a busy machine; the
    // optimised program has to stay below one second.
    let limit = if cfg!(debug_assertions) { 20 } else { 1 };
    assert!(took < Duration::from_secs(limit), "{took:?}");
    assert!(
        desk.rows(FolderRole::Inbox)
            .iter()
            .all(|(_, seen, _)| *seen)
    );
    let steps = desk.log.steps(job).expect("a look");
    assert_eq!(steps.len(), 74);
    let tally = desk.log.job(job).expect("a look").expect("a job").tally;
    // Those that were read before are no work and are no part of the undo.
    assert_eq!((tally.total, tally.done), (MESSAGES, MESSAGES / 3));

    let start = Instant::now();
    desk.jobs.undo(job).expect("an undo");
    eprintln!("undone in {:?}", start.elapsed());
    assert_eq!(desk.rows(FolderRole::Inbox), before);
}
