//! What people see of a mailbox, computed from stored health and the clock.

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use letter_accounts::AccountId;
use letter_mail::{AccountState, Failure, FailureKind, FolderHealth, FolderRole};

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
    assert_eq!(
        AccountState::of(&good, Some((5, 9)), noon()),
        AccountState::CatchingUp { read: 5, total: 9 }
    );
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
