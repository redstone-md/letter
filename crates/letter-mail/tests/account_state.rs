//! What people see of a mailbox, computed from stored health and the clock.

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use letter_accounts::AccountId;
use letter_mail::{AccountState, Failure, FailureKind, FolderHealth, FolderRole, Progress};

fn noon() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 28, 12, 0, 0)
        .single()
        .expect("a date")
}

fn ago(minutes: i64) -> DateTime<Utc> {
    noon() - TimeDelta::minutes(minutes)
}

fn answered(role: FolderRole, minutes_ago: i64) -> FolderHealth {
    FolderHealth {
        account: AccountId::from_address("mira@example.com"),
        remote_name: role.as_str().to_owned(),
        role,
        last_ok: Some(ago(minutes_ago)),
        failing_since: None,
        failure: None,
        next_try: None,
    }
}

fn failing(role: FolderRole, kind: FailureKind, minutes: i64) -> FolderHealth {
    FolderHealth {
        failing_since: Some(ago(minutes)),
        failure: Some(Failure {
            kind,
            detail: String::new(),
        }),
        next_try: Some(ago(-1)),
        ..answered(role, 60)
    }
}

#[test]
fn a_mailbox_is_current_only_while_all_its_folders_answer() {
    use FolderRole::{Inbox, Other, Spam};
    let state = |folders: &[FolderHealth]| AccountState::of(folders, None, noon());
    let catching_up = AccountState::CatchingUp { read: 0, total: 0 };
    let waiting = |reason| AccountState::Waiting {
        until: ago(-1),
        reason,
    };

    let good = [answered(Inbox, 9), answered(Spam, 9), answered(Other, 29)];
    assert_eq!(state(&good), AccountState::Current);
    // The computer slept: nobody failed, and nobody asked either.
    assert_eq!(state(&[answered(Inbox, 11)]), catching_up);
    assert_eq!(
        state(&[answered(Inbox, 1), answered(Spam, 11)]),
        catching_up
    );
    // A time from the future proves nothing.
    assert_eq!(state(&[answered(Inbox, -60)]), catching_up);
    assert_eq!(
        state(&[
            answered(Inbox, 1),
            failing(Spam, FailureKind::SlowedDown, 1)
        ]),
        waiting(FailureKind::SlowedDown)
    );
    // One folder that the server refuses is shown at the folder.
    let refused = failing(Other, FailureKind::FolderRefused, 600);
    assert_eq!(state(&[answered(Inbox, 1), refused]), AccountState::Current);
    let half = Progress {
        read: 5,
        total: 9,
        is_over: false,
    };
    assert_eq!(
        AccountState::of(&good, Some(half), noon()),
        AccountState::CatchingUp { read: 5, total: 9 }
    );
}

/// Seen in a first look: "ready" stood under a mailbox while nothing of it was
/// here.
#[test]
fn a_mailbox_is_not_current_before_its_history_is_said_to_be_over() {
    let good = [answered(FolderRole::Inbox, 1)];
    let state = |read, total, is_over| {
        let progress = Progress {
            read,
            total,
            is_over,
        };
        AccountState::of(&good, Some(progress), noon())
    };

    let unknown = AccountState::CatchingUp { read: 0, total: 0 };
    assert_eq!(state(0, 0, false), unknown);
    // The headers are here and the texts are not.
    let bare = AccountState::CatchingUp { read: 9, total: 9 };
    assert_eq!(state(9, 9, false), bare);
    assert_eq!(state(9, 9, true), AccountState::Current);
    // A mailbox may be empty.
    assert_eq!(state(0, 0, true), AccountState::Current);
}

#[test]
fn an_inbox_counts_as_not_read_two_minutes_after_the_first_failure() {
    let state = |kind, minutes| {
        AccountState::of(&[failing(FolderRole::Inbox, kind, minutes)], None, noon())
    };
    let not_read = |since, reason| AccountState::NotRead { since, reason };

    assert!(matches!(
        state(FailureKind::Offline, 1),
        AccountState::Waiting { .. }
    ));
    assert_eq!(
        state(FailureKind::Offline, 2),
        not_read(Some(ago(60)), FailureKind::Offline)
    );
    // Nothing is tried again here, so there is nothing to wait for.
    assert_eq!(
        state(FailureKind::PasswordRefused, 0),
        not_read(Some(ago(60)), FailureKind::PasswordRefused)
    );
    assert_eq!(
        AccountState::of(&[], None, noon()),
        not_read(None, FailureKind::Other)
    );
}
