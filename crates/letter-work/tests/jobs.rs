//! The log of jobs, through its port.

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{AccountId, MessageKey, PortError};
use letter_mail::{
    Flag, ItemOutcome, JobId, JobLog, JobOrigin, JobState, MailChange, NewJob, NewStep, Step,
    StepAction, StepItem, StepResult, StepState,
};
use letter_work::WorkStore;

const OPS: &str = "ops@example.com";

fn minute(minutes: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-11-02T08:00:00Z".parse().expect("date");
    start + TimeDelta::minutes(minutes)
}

fn account() -> AccountId {
    AccountId::from_address(OPS)
}

fn step(account: &str, messages: std::ops::Range<u32>) -> NewStep {
    NewStep {
        account: AccountId::from_address(account),
        folder: "INBOX".into(),
        uid_validity: 7,
        action: StepAction::Mark {
            flag: Flag::Seen,
            on: true,
        },
        items: messages
            .map(|number| StepItem {
                key: MessageKey::parse(&format!("id:{number:032x}|{account}")).expect("key"),
                uid: Some(number),
                was_seen: false,
                was_flagged: number % 2 == 0,
                labels_before: vec!["Bills".into()],
                uid_after: None,
                outcome: ItemOutcome::Waiting,
                build: None,
            })
            .collect(),
    }
}

fn job(steps: Vec<NewStep>) -> NewJob {
    NewJob {
        origin: JobOrigin::You,
        change: MailChange::Seen(true),
        reason: String::new(),
        undo_of: None,
        is_urgent: false,
        hold_until: None,
        steps,
    }
}

fn result(outcomes: &[ItemOutcome]) -> StepResult {
    StepResult {
        state: StepState::Done,
        uid_validity_after: Some(9),
        error: None,
        items: outcomes
            .iter()
            .map(|outcome| (*outcome, Some(40)))
            .collect(),
    }
}

fn add(log: &WorkStore, minutes: i64, job: &NewJob) -> Result<JobId, PortError> {
    let id = log.add(minute(minutes), job)?;
    log.start(id)?;
    Ok(id)
}

fn take(log: &WorkStore) -> Option<Step> {
    log.take(&account(), minute(1)).expect("a look")
}

fn state(log: &WorkStore, id: JobId) -> JobState {
    log.job(id).expect("a look").expect("a job").state
}

#[test]
fn a_small_act_goes_before_a_large_one_unless_they_share_a_message() {
    let log = WorkStore::in_memory().expect("store");
    let large = job(vec![
        step(OPS, 0..3),
        step(OPS, 3..6),
        step("b@example.com", 0..3),
    ]);
    let large = add(&log, 0, &large).expect("a job");
    let urgent = |messages| NewJob {
        is_urgent: true,
        ..job(vec![step(OPS, messages)])
    };
    let apart = add(&log, 0, &urgent(9..10)).expect("a job");
    // The later change of message 4 has to be the last one on the server.
    let after = add(&log, 0, &urgent(4..5)).expect("a job");

    let first = take(&log).expect("a step");
    assert_eq!((first.job, first.attempts), (apart, 1));
    assert_eq!(first.content, step(OPS, 9..10));
    let second = take(&log).expect("a step");
    assert_eq!(second.job, large);
    assert_eq!(
        second.content,
        step(OPS, 3..6),
        "what holds up the urgent one"
    );
    // While that one is out, the rest goes on.
    assert_eq!(take(&log).expect("a step").content, step(OPS, 0..3));
    assert_eq!(take(&log), None);

    log.finish(second.id, &result(&[ItemOutcome::Done; 3]))
        .expect("an end");
    assert_eq!(take(&log).expect("a step").job, after);
}

#[test]
fn a_step_that_was_out_when_the_program_ended_is_found_again() {
    let folder = tempfile::tempdir().expect("a folder");
    let open = || {
        let copies = folder.path().join("copies");
        WorkStore::open(&folder.path().join("work.db"), &copies).expect("a store")
    };
    let log = open();
    let id = add(&log, 0, &job(vec![step(OPS, 0..2), step(OPS, 2..4)])).expect("a job");
    let sent = take(&log).expect("a step");
    drop(log);

    let log = open();
    let found = log.interrupted().expect("a look");
    assert_eq!(found, [sent]);
    log.postpone(found[0].id, minute(5), "lost")
        .expect("a rest");
    assert_eq!(log.unfinished().expect("a look")[0].id, id);

    let other = take(&log).expect("the other step");
    assert_eq!(take(&log), None);
    let next = log.next_at(&account(), minute(1)).expect("a look");
    assert_eq!(next, Some(minute(5)));
    use ItemOutcome::{Ambiguous, ChangedElsewhere, Done, Refused};
    let first = result(&[Done, Ambiguous]);
    log.finish(other.id, &first).expect("an end");
    log.finish(other.id, &first).expect("the same end again");
    let again = log.take(&account(), minute(5)).expect("a look");
    let again = again.expect("the first step");
    assert_eq!(again.attempts, 2);
    assert_eq!(state(&log, id), JobState::Running);
    log.finish(again.id, &result(&[Refused, ChangedElsewhere]))
        .expect("an end");

    let ended = log.job(id).expect("a look").expect("a job");
    assert_eq!(ended.state, JobState::Done);
    let tally = ended.tally;
    assert_eq!((tally.total, tally.done, tally.refused), (4, 1, 1));
    assert_eq!((tally.elsewhere, tally.ambiguous), (1, 1));
    assert_eq!(log.next_at(&account(), minute(6)).expect("a look"), None);
}

#[test]
fn only_what_never_went_out_is_cancelled() {
    let log = WorkStore::in_memory().expect("store");
    let held = NewJob {
        hold_until: Some(minute(2)),
        ..job(vec![step(OPS, 0..2)])
    };
    let held = add(&log, 0, &held).expect("a job");
    assert_eq!(take(&log), None, "it is held");
    assert!(log.cancel(held).expect("an end"));
    assert_eq!(state(&log, held), JobState::Cancelled);

    let id = add(&log, 0, &job(vec![step(OPS, 0..2), step(OPS, 2..4)])).expect("a job");
    let tried = take(&log).expect("a step");
    // It may have reached the server before the line broke.
    log.postpone(tried.id, minute(1), "lost").expect("a rest");
    assert!(!log.cancel(id).expect("a half end"));
    let states: Vec<_> = log
        .steps(id)
        .expect("a look")
        .iter()
        .map(|step| step.state)
        .collect();
    assert_eq!(states, [StepState::Waiting, StepState::Cancelled]);
    let again = take(&log).expect("the tried step");
    log.finish(again.id, &result(&[ItemOutcome::Done; 2]))
        .expect("an end");
    assert_eq!(state(&log, id), JobState::Done);
}

#[test]
fn a_job_is_undone_once_and_its_numbers_outlive_its_steps() {
    let log = WorkStore::in_memory().expect("store");
    let id = add(&log, 0, &job(vec![step(OPS, 0..2)])).expect("a job");
    let sent = take(&log).expect("a step");
    log.finish(sent.id, &result(&[ItemOutcome::Done; 2]))
        .expect("an end");
    let undo = NewJob {
        undo_of: Some(id),
        ..job(vec![step(OPS, 0..2)])
    };
    let first = add(&log, 1, &undo).expect("an undo");
    add(&log, 1, &undo).expect_err("a second undo");
    log.cancel(first).expect("an end");
    let second = add(&log, 1, &undo).expect("an undo after all");
    let undone = log.job(id).expect("a look").expect("a job");
    assert_eq!(undone.undone_by, Some(second));

    let later = minute(60);
    log.clean_up(later, minute(-60)).expect("a cleaning");
    assert!(log.steps(id).expect("a look").is_empty());
    assert!(!log.cancel(id).expect("a look"), "it did go out");
    assert_eq!(log.steps(second).expect("a look").len(), 1, "not finished");
    let kept = log.jobs(minute(0), 10).expect("a journal");
    assert_eq!(
        kept.iter().map(|job| job.id).collect::<Vec<_>>(),
        [second, first, id]
    );
    assert_eq!(kept[2].tally.done, 2);

    log.clean_up(later, later).expect("a cleaning");
    assert_eq!(log.jobs(minute(0), 10).expect("a journal").len(), 1);
}

/// Asking too early costs a connection and a login each time.
#[test]
fn a_step_is_due_when_what_holds_it_up_is() {
    let log = WorkStore::in_memory().expect("store");
    let next = |now| log.next_at(&account(), now).expect("a look");
    add(&log, 0, &job(vec![step(OPS, 0..2)])).expect("a job");
    assert_eq!(next(minute(1)), Some(minute(1)));
    let first = take(&log).expect("a step");
    assert_eq!(next(minute(1)), None);
    add(&log, 1, &job(vec![step(OPS, 1..2)])).expect("a job");
    // Another connection has the older one.
    assert_eq!(next(minute(1)), Some(minute(1) + Step::MEANWHILE));
    log.postpone(first.id, minute(30), "busy").expect("a rest");
    assert_eq!(next(minute(1)), Some(minute(30)));
    assert_eq!(next(minute(30)), Some(minute(30)));
}

#[test]
fn a_step_that_a_newer_job_builds_on_is_not_cancelled() {
    let log = WorkStore::in_memory().expect("store");
    let add = |messages| add(&log, 0, &job(vec![step(OPS, messages)])).expect("a job");
    let (first, second) = (add(0..2), add(1..3));
    assert!(!log.cancel(first).expect("a look"));
    assert_eq!(state(&log, first), JobState::Waiting);
    assert!(log.cancel(second).expect("an end"));
    assert_eq!(log.cancellable(first).expect("a look").len(), 1);
    assert!(log.cancel(first).expect("an end"));
}

#[test]
fn a_paused_job_waits_and_only_what_a_newer_act_needs_goes_along() {
    let log = WorkStore::in_memory().expect("store");
    let large = add(&log, 0, &job(vec![step(OPS, 0..2), step(OPS, 2..4)])).expect("a job");
    log.pause(large, true).expect("a stop");
    assert_eq!(take(&log), None);
    assert_eq!(log.next_at(&account(), minute(1)).expect("a look"), None);
    let later = add(&log, 1, &job(vec![step(OPS, 3..4)])).expect("a job");
    let along = take(&log).expect("a step");
    assert_eq!(along.content, step(OPS, 2..4), "what holds up the new one");
    log.postpone(along.id, minute(9), "lost").expect("a rest");
    log.pause(large, false).expect("a start");
    assert_eq!(take(&log).expect("a step").job, large);
    assert_eq!(take(&log).expect("a step").id, along.id, "it rests no more");
    assert_eq!(state(&log, later), JobState::Waiting);
}

/// Whoever goes back to a copy of the morning must not delete once more what
/// was brought back at noon.
#[test]
fn an_older_copy_of_the_data_does_not_repeat_yesterdays_jobs() {
    let folder = tempfile::tempdir().expect("folder");
    let file = folder.path().join("work.sqlite3");
    let open = || WorkStore::open(&file, &folder.path().join("copies")).expect("open");
    let log = open();
    let id = add(&log, 0, &job(vec![step(OPS, 0..3)])).expect("a job");
    log.copy_daily(minute(0).date_naive()).expect("copy");
    assert!(log.cancel(id).expect("cancel"));
    drop(log);
    std::fs::remove_file(&file).expect("lose the file");

    let log = open();

    assert!(log.recovery().is_some());
    assert_eq!(log.take(&account(), minute(1)).expect("take"), None);
    let steps = log.steps(id).expect("steps");
    assert_eq!(steps[0].state, StepState::Prepared);
}
