//! Kept copies, Later, health of the folders and the times Letter ran.

use std::{sync::Barrier, thread};

use crate::support::*;
use letter_attention::{
    AccountId, CaseId, KeptCopies, KeptCopy, NewReturn, PortError, ReturnId, ReturnItem, Returns,
    RunLog,
};
use letter_mail::{DailyTraffic, Failure, FailureKind, FolderHealth, FolderRole, HealthLog};

fn copy(source: &str, is_complete: bool) -> KeptCopy {
    KeptCopy {
        key: key(1),
        source: source.repeat(1000).into_bytes(),
        is_complete,
        server_deletes_at: Some(day(20)),
    }
}

/// The provider empties its spam folder; the source is still here.
#[test]
fn a_kept_copy_is_only_replaced_by_a_better_one() {
    let store = store();
    store.keep(&copy("Subject: short", false)).expect("keep");
    let full = copy("Subject: the whole source", true);
    store.keep(&full).expect("keep");
    store
        .keep(&copy("Subject: headers and much more of it", false))
        .expect("keep");

    assert_eq!(store.copy(&key(1)).expect("read"), Some(full));
    assert_eq!(store.vanishing_before(day(23)).expect("read"), [key(1)]);
    assert!(store.vanishing_before(day(20)).expect("read").is_empty());
}

#[test]
fn a_reopened_item_keeps_its_copy() {
    let store = store();
    let full = copy("Subject: ticket", true);
    store.keep(&full).expect("keep");
    store.release_at(&key(1), day(30)).expect("release");
    assert!(store.vanishing_before(day(23)).expect("read").is_empty());
    store.keep(&full).expect("keep again");
    assert_eq!(store.clean_up(day(31)).expect("clean"), 0);

    store.release_at(&key(1), day(40)).expect("release");
    assert_eq!(store.clean_up(day(39)).expect("clean"), 0);
    assert_eq!(store.clean_up(day(40)).expect("clean"), 1);
    assert!(!store.has(&key(1)).expect("read"));
    assert_eq!(store.copy(&key(1)).expect("read"), None);
}

#[test]
fn an_item_is_away_once_and_due_until_it_is_brought_back() {
    let store = store();
    let away = |item, due| NewReturn {
        item,
        due,
        time_zone: chrono_tz::Europe::Prague,
        until_answer: true,
        note: "ask Mira first".into(),
    };
    let case = ReturnItem::Case(CaseId(4));
    let mail = ReturnItem::Mail(key(2));
    let first = store
        .put_away(hour(0), &away(case.clone(), day(3)))
        .expect("put");
    store
        .put_away(hour(0), &away(mail.clone(), day(2)))
        .expect("put");
    let changed = store
        .put_away(hour(1), &away(case.clone(), day(1)))
        .expect("put");

    assert_eq!(first, changed);
    let found = store.of(&case).expect("read").expect("away");
    assert_eq!(
        (found.content, found.put_away_at),
        (away(case.clone(), day(1)), hour(1))
    );
    let items = |found: Vec<letter_attention::Return>| -> Vec<_> {
        found.into_iter().map(|found| found.content.item).collect()
    };
    assert_eq!(items(store.waiting().expect("read")), [case.clone(), mail]);
    assert_eq!(
        items(store.due(day(1)).expect("read")),
        std::slice::from_ref(&case)
    );

    store.brought_back(first, day(1)).expect("back");
    store.brought_back(first, day(1)).expect("back again");
    assert_eq!(store.of(&case).expect("read"), None);
    let unknown = store.brought_back(ReturnId(99), day(1));
    assert!(matches!(unknown, Err(PortError::NotFound(_))));
}

#[test]
fn the_health_of_a_folder_is_replaced_and_traffic_adds_up() {
    let store = store();
    let account = AccountId::from_address("ops@example.com");
    let failing = FolderHealth {
        account: account.clone(),
        remote_name: "Projekty/&AWE-".into(),
        role: FolderRole::Other,
        last_ok: Some(hour(0)),
        failing_since: Some(hour(1)),
        failure: Some(Failure {
            kind: FailureKind::FolderRefused,
            detail: "NO [NOPERM]".into(),
        }),
        next_try: Some(hour(2)),
    };
    let well = FolderHealth {
        failing_since: None,
        failure: None,
        next_try: None,
        last_ok: Some(hour(2)),
        ..failing.clone()
    };
    store.save(&failing).expect("save");
    assert_eq!(store.folders(&account).expect("read"), [failing]);
    store.save(&well).expect("save");
    assert_eq!(
        store.folders(&account).expect("read"),
        std::slice::from_ref(&well)
    );
    store.forget(&account, &well.remote_name).expect("forget");
    assert!(store.folders(&account).expect("read").is_empty());

    let today = DailyTraffic {
        account: account.clone(),
        day: hour(0).date_naive(),
        bytes: 700,
    };
    store.add_traffic(&today).expect("add");
    assert_eq!(store.add_traffic(&today).expect("add"), 1400);
    assert_eq!(
        store.traffic(&account, day(1).date_naive()).expect("read"),
        0
    );
    let huge = DailyTraffic {
        bytes: u64::MAX,
        ..today
    };
    assert!(store.add_traffic(&huge).expect("add") > 1400);
}

#[test]
fn a_start_says_when_letter_was_last_alive() {
    let store = store();
    assert_eq!(store.started(hour(0)).expect("start"), None);
    store.alive(hour(5)).expect("alive");
    assert_eq!(store.started(hour(9)).expect("start"), Some(hour(5)));
    assert_eq!(store.started(hour(9)).expect("repeated"), Some(hour(5)));
}

/// Letting go of an old copy and keeping it anew happen at the same time.
#[test]
fn a_copy_is_there_after_it_was_kept() {
    let store = store();
    let full = copy("Subject: ticket", true);
    for round in 0..2000 {
        store.keep(&full).expect("keep");
        store.release_at(&key(1), day(1)).expect("release");
        let start = Barrier::new(2);
        thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                store.clean_up(day(2)).expect("clean")
            });
            start.wait();
            store.keep(&full).expect("keep again");
        });
        assert!(store.has(&key(1)).expect("read"), "round {round}");
    }
}
