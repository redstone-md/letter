//! No alert is lost and none is doubled.

use crate::support::*;
use letter_attention::{AlertBook, AlertSort, AlertState, Ledger, SignalLog, TextKey};
use letter_work::WorkStore;

fn due(store: &WorkStore) -> usize {
    store.due().expect("due").len()
}

#[test]
fn a_crash_between_writing_and_showing_shows_it_once() {
    let store = store();
    let id = store
        .request(hour(0), &alert(1, "ticket"))
        .expect("request");
    // Killed here; the analysis runs again at the next start.
    assert_eq!(
        store
            .request(hour(1), &alert(1, "ticket"))
            .expect("request"),
        id
    );
    let waiting = store.due().expect("due");
    assert_eq!((waiting.len(), waiting[0].count), (1, 1));
    assert_eq!(waiting[0].request, alert(1, "ticket"));

    store.posted(id, hour(2)).expect("post");
    store
        .request(hour(3), &alert(1, "ticket"))
        .expect("request");
    assert_eq!(due(&store), 0);
    let standing = &store.unanswered().expect("read")[0];
    assert_eq!(
        (standing.posted_at, standing.repeated_at),
        (Some(hour(2)), None)
    );

    store.posted(id, hour(3)).expect("repeat");
    store.posted(id, hour(4)).expect("repeat");
    assert_eq!(
        store.unanswered().expect("read")[0].repeated_at,
        Some(hour(3))
    );
    store.opened(id).expect("open");
    assert!(store.unanswered().expect("read").is_empty());
}

/// A forged ticket at 08:00 does not use up the alert of the real one at 17:10.
#[test]
fn a_forged_mail_does_not_hide_the_real_one() {
    let store = store();
    let mut forged = alert(1, "forged text, evil.example");
    forged.is_unconfirmed = true;
    let first = store.request(hour(0), &forged).expect("request");
    store.posted(first, hour(0)).expect("post");
    let mut repeated = forged.clone();
    repeated.message = key(2);
    store.request(hour(1), &repeated).expect("request");
    assert_eq!(due(&store), 0, "the standing alert is only counted up");

    let mut real = alert(3, "real text, host.example");
    real.is_unconfirmed = true;
    store.request(hour(9), &real).expect("request");

    assert_eq!(due(&store), 1);
    let today = store.unconfirmed_since(&host(), hour(0)).expect("read");
    let counts: Vec<_> = today.iter().map(|alert| alert.count).collect();
    assert_eq!(counts, [2, 1]);
    // Whoever asks for another sender learns how much rang today, and no line
    // of a digest.
    let mut line = alert(4, "a line");
    line.sort = AlertSort::Digest;
    line.is_unconfirmed = true;
    store.request(hour(9), &line).expect("request");
    let others = store.unconfirmed_since(&organisation("other.example"), hour(0));
    assert_eq!(others.expect("read").len(), 2);
}

/// Their limit counts over all of them.
#[test]
fn alerts_of_strangers_are_found_whoever_asks() {
    let store = store();
    let mut stranger = alert(1, "a stranger");
    stranger.is_from_stranger = true;
    store.request(hour(0), &stranger).expect("request");
    let asked = |party| store.unconfirmed_since(&party, hour(0)).expect("read");
    assert_eq!(asked(organisation("other.example")).len(), 1);

    // Known now, so it no longer uses up the limit.
    let mut known = alert(2, "a stranger");
    known.is_from_stranger = false;
    store.request(hour(1), &known).expect("request");
    let others = asked(organisation("other.example"));
    assert!(others.iter().all(|alert| !alert.request.is_from_stranger));
}

#[test]
fn an_undecided_notice_alerts_once_a_day_with_its_count() {
    let store = store();
    let notice = |number| {
        let mut request = alert(number, "disk check failed");
        request.text = Some(TextKey("disk".into()));
        request
    };
    let id = store.request(day(0), &notice(1)).expect("request");
    store.posted(id, day(0)).expect("post");
    store.opened(id).expect("open");
    store.request(hour(3), &notice(2)).expect("request");
    assert_eq!(due(&store), 0);

    store.request(hour(23), &notice(3)).expect("request");
    let again = &store.due().expect("due")[0];
    assert_eq!((again.id, again.count, again.posted_at), (id, 3, None));
    assert_eq!(again.request.message, key(3));
}

#[test]
fn a_new_message_after_a_settled_alert_is_announced() {
    let store = store();
    let id = store
        .request(hour(0), &alert(1, "ticket"))
        .expect("request");
    store.dropped(id).expect("drop");
    assert_eq!(due(&store), 0);

    store
        .request(hour(1), &alert(2, "ticket"))
        .expect("request");
    assert_eq!(due(&store), 1);
}

#[test]
fn a_case_that_is_none_is_not_announced() {
    let store = store();
    let case = store
        .apply(&key(1), hour(0), &open(ticket()))
        .expect("apply");
    let mut request = alert(1, "ticket");
    request.case = case;
    store.request(hour(0), &request).expect("request");

    store.detach(&key(1)).expect("detach");

    assert_eq!(due(&store), 0);
    let of_case = store.of_case(case.expect("case")).expect("read");
    assert_eq!(of_case[0].state, AlertState::Dropped);
}

#[test]
fn a_shown_alert_of_a_case_that_is_none_is_not_repeated() {
    let store = store();
    let case = store
        .apply(&key(1), hour(0), &open(ticket()))
        .expect("apply");
    let mut request = alert(1, "ticket");
    request.case = case;
    let id = store.request(hour(0), &request).expect("request");
    store.posted(id, hour(0)).expect("post");

    store.detach(&key(1)).expect("detach");

    assert!(store.unanswered().expect("read").is_empty());
}

/// The same words first came from a sender nobody could confirm.
#[test]
fn a_confirmed_or_more_urgent_mail_is_announced_after_a_weaker_one() {
    let store = store();
    let mut weak = alert(1, "ticket");
    weak.is_unconfirmed = true;
    let id = store.request(hour(0), &weak).expect("request");
    store.posted(id, hour(0)).expect("post");
    store.opened(id).expect("open");

    store
        .request(hour(1), &alert(2, "ticket"))
        .expect("request");
    let due = store.due().expect("due");
    assert_eq!(due.len(), 1);
    assert!(!due[0].request.is_unconfirmed);

    store.posted(id, hour(1)).expect("post");
    let mut urgent = alert(3, "ticket");
    urgent.sort = AlertSort::AtOnce;
    store.request(hour(2), &urgent).expect("request");
    assert_eq!(store.due().expect("due")[0].request.sort, AlertSort::AtOnce);
}

#[test]
fn a_reminder_days_later_is_announced_although_the_first_alert_was_ignored() {
    let store = store();
    let id = store.request(day(0), &alert(1, "ticket")).expect("request");
    store.posted(id, day(0)).expect("post");

    store
        .request(hour(1), &alert(2, "ticket"))
        .expect("request");
    assert_eq!(due(&store), 0, "the first one still stands");
    store.request(day(2), &alert(3, "ticket")).expect("request");

    assert_eq!(due(&store), 1);
}

#[test]
fn a_reminder_is_known_after_a_restart() {
    let folder = tempfile::tempdir().expect("folder");
    let open = || {
        WorkStore::open(
            &folder.path().join("work.sqlite3"),
            &folder.path().join("copies"),
        )
        .expect("store")
    };
    let names = ["case/7/half", "digest"].map(String::from);
    open()
        .note(&names.clone().map(|name| (name, hour(1))))
        .expect("noted");
    open()
        .note(&[(names[1].clone(), hour(2))])
        .expect("noted again");
    open().forget(&names[..1]).expect("forgotten");

    let left = open().signals().expect("read");
    assert_eq!(
        left.into_iter().collect::<Vec<_>>(),
        [("digest".into(), hour(2))]
    );
}
