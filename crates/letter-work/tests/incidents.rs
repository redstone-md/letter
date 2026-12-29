//! Troubles on the real store: computed from notices in any order, told once.
//! All mail is invented.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    AlertBook, BrokenPattern, CaseChange, CaseId, CaseState, ClosedBy, Incident, IncidentWatch,
    Incidents, Ledger, MessageKey, OrganisationId, Party, Raised, ServiceState, StateEvent, Stream,
    Topic,
};
use letter_work::WorkStore;

fn store() -> Arc<WorkStore> {
    Arc::new(WorkStore::in_memory().expect("a store"))
}

fn minute(minutes: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2027-03-01T08:00:00Z".parse().expect("a date");
    start + TimeDelta::minutes(minutes)
}

fn stream(domain: &str, object: &str) -> Stream {
    Stream {
        party: Party::Organisation(OrganisationId::new(domain)),
        topic: Topic::Attack,
        object: object.into(),
    }
}

fn event(stream: &Stream, at: i64, state: ServiceState) -> StateEvent {
    let name = format!("{}|{at}|{state:?}", stream.object);
    let number = name.bytes().fold(7_u128, |sum, byte| {
        sum.wrapping_mul(1_000_003).wrapping_add(byte.into())
    });
    StateEvent {
        message: MessageKey::parse(&format!("id:{number:032x}|ops@me.example")).expect("a key"),
        stream: stream.clone(),
        state,
        at: minute(at),
        who: "Host Nord".into(),
        title: format!("Attack detected on {}", stream.object),
    }
}

fn trouble(stream: &Stream, at: i64) -> StateEvent {
    event(stream, at, ServiceState::Trouble)
}

fn normal(stream: &Stream, at: i64) -> StateEvent {
    event(stream, at, ServiceState::Normal)
}

fn note(work: &WorkStore, events: &[StateEvent]) {
    for event in events {
        work.note(event).expect("noted");
    }
}

fn tell(work: &Arc<WorkStore>, at: i64, pattern: &BrokenPattern) -> CaseId {
    let watch = IncidentWatch::new(work.clone());
    watch
        .tell(&**work, &**work, minute(at), pattern)
        .expect("told")
}

/// A pattern whose case the user closed comes back into sight when it grows,
/// with the name it had and without a second alert.
#[test]
fn a_growing_event_reopens_its_case() {
    let work = store();
    let watch = IncidentWatch::new(work.clone());
    let servers: Vec<Stream> = (0..8)
        .map(|number| stream("host.example", &format!("web-{number}")))
        .collect();
    for server in &servers[..6] {
        note(&work, &[trouble(server, 0)]);
    }
    let broken = watch.check(minute(1)).expect("checked");
    let case = tell(&work, 1, &broken[0]);
    let title = work
        .case(case)
        .expect("read")
        .expect("a case")
        .content
        .title;
    work.set_state(case, CaseState::Done, ClosedBy::You, minute(2))
        .expect("closed");
    note(&work, &[trouble(&servers[6], 3)]);
    let grown = watch.check(minute(4)).expect("checked");
    assert_eq!(tell(&work, 4, &grown[0]), case);

    let known = work.case(case).expect("read").expect("a case");
    assert_eq!(known.state, CaseState::NeedsMe);
    assert_eq!(known.content.title, title);
    assert_eq!(known.content.objects.len(), 7);
    assert_eq!(work.due().expect("asked").len(), 1);

    let normal: Vec<StateEvent> = servers[..7].iter().map(|it| normal(it, 9)).collect();
    note(&work, &normal);
    assert!(watch.settle(&*work, minute(9), case).expect("settled"));
}

/// Every question gives what the plain rule computes from all notices, also
/// where only a part of a long stream is read.
#[test]
fn the_order_of_reading_does_not_matter() {
    let web = stream("host.example", "web-1");
    // Repeated starts and ends, one of them at the same minute as a start.
    let mut events: Vec<StateEvent> = (0..120)
        .flat_map(|number| {
            let at = number * 10;
            let again = (number % 3 == 0).then(|| trouble(&web, at + 2));
            let same = (number % 7 == 0).then(|| normal(&web, at));
            let end = (number != 119).then(|| normal(&web, at + 5));
            [Some(trouble(&web, at)), again, same, end]
        })
        .flatten()
        .collect();
    let expected = Incident::all_in(events.clone());
    let newest_first = |count: usize| -> Vec<Incident> {
        let ended = expected.iter().rev().filter(|it| it.ended_at.is_some());
        ended.take(count).cloned().collect()
    };
    for _ in 0..3 {
        // Another order each time.
        let (even, odd): (Vec<_>, Vec<_>) = events
            .into_iter()
            .enumerate()
            .partition(|(at, _)| at % 2 == 0);
        events = odd
            .into_iter()
            .rev()
            .chain(even)
            .map(|(_, it)| it)
            .collect();
        let work = store();
        note(&work, &events);
        note(&work, &events[..20]);

        for count in [1, 3, 20, 500] {
            let ended = work.ended(&web, count).expect("read");
            assert_eq!(ended, newest_first(count), "the last {count}");
        }
        assert_eq!(work.open().expect("read"), expected[expected.len() - 1..]);
        // Minute 1002 is a reminder of the trouble of minute 990 or 1000.
        for since in [0, 995, 1001, 1002, 1005, 1190, 1191] {
            let started = work.started_since(&web.party, minute(since)).expect("read");
            let wanted = expected.iter().filter(|it| it.started_at >= minute(since));
            assert_eq!(
                started,
                wanted.cloned().collect::<Vec<_>>(),
                "since {since}"
            );
        }
    }
}

#[test]
fn a_notice_is_replaced_and_taken_back() {
    let work = store();
    let web = stream("host.example", "web-1");
    let (start, mut end) = (trouble(&web, 0), normal(&web, 5));
    note(&work, &[start.clone(), end.clone()]);
    assert!(work.open().expect("read").is_empty());
    assert!(work.tells_ends(&web.party, Topic::Attack).expect("read"));
    assert!(!work.tells_ends(&web.party, Topic::Check).expect("read"));

    end.stream.object = "web-2".into();
    note(&work, &[end.clone()]);
    assert_eq!(work.open().expect("read").len(), 1);
    work.forget(&start.message).expect("forgotten");
    work.forget(&start.message).expect("nothing to forget");
    assert!(work.open().expect("read").is_empty());
}

#[test]
fn joined_domains_are_one_party() {
    let work = store();
    let old = stream("old-host.example", "web-1");
    let new = stream("host.example", "web-1");
    note(
        &work,
        &[trouble(&old, 0), normal(&new, 5), trouble(&old, 9)],
    );
    let half = Some(TimeDelta::minutes(30));
    work.set_limit(&old, half).expect("set");
    assert_eq!(work.open().expect("read").len(), 1);
    assert!(work.ended(&new, 5).expect("read").is_empty());

    work.join_domain(&OrganisationId::new("host.example"), "old-host.example")
        .expect("joined");
    let open = work.open().expect("read");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].stream, new, "named as it is now");
    assert_eq!(work.ended(&new, 5).expect("read").len(), 1);
    assert_eq!(work.ended(&old, 5).expect("read").len(), 1);
    assert_eq!(
        work.started_since(&old.party, minute(0))
            .expect("read")
            .len(),
        2
    );
    assert_eq!(
        work.parties_since(minute(0)).expect("read"),
        std::slice::from_ref(&new.party)
    );
    assert_eq!(work.limit(&new).expect("read"), half);

    work.set_limit(&new, None).expect("taken back");
    assert_eq!(work.limit(&old).expect("read"), None);
}

/// Acceptance: case and alert after an hour, one of each, even when the program
/// stops in between or older mail arrives later.
#[test]
fn an_open_attack_is_one_case_and_one_alert() {
    let work = store();
    let watch = IncidentWatch::new(work.clone());
    let web = stream("host.example", "192.0.2.14");
    note(&work, &[trouble(&web, 0)]);
    assert!(watch.check(minute(60)).expect("checked").is_empty());

    let broken = watch.check(minute(61)).expect("checked");
    assert_eq!(broken.len(), 1);
    // The program opened the case and stopped before it noted that.
    let change = CaseChange::Open(Box::new(broken[0].content.clone()));
    let first = work.apply(&broken[0].message, minute(61), &change);
    let again = watch.check(minute(62)).expect("checked");
    let case = tell(&work, 62, &again[0]);
    assert_eq!(first.expect("applied"), Some(case));
    assert!(watch.check(minute(63)).expect("checked").is_empty());
    assert_eq!(work.due().expect("asked").len(), 1);

    // An earlier notice of the same attack is read afterwards.
    note(&work, &[trouble(&web, -20)]);
    assert!(watch.check(minute(64)).expect("checked").is_empty());
    let told = work.told_by(case).expect("read").expect("told");
    assert_eq!(told.incidents, [trouble(&web, 0).message]);

    // The next attack is another one.
    note(&work, &[normal(&web, 70), trouble(&web, 80)]);
    let next = watch.check(minute(141)).expect("checked");
    assert_eq!(next.len(), 1);
    assert_ne!(tell(&work, 141, &next[0]), case);
}

#[test]
fn what_was_told_stays_with_its_first_case() {
    let work = store();
    let keys = [1, 2, 3].map(|at| trouble(&stream("host.example", "web-1"), at).message);
    let raised = |numbers: &[usize], case: i64| Raised {
        why: letter_attention::Broken::OpenTooLong,
        incidents: numbers.iter().map(|at| keys[*at].clone()).collect(),
        case: CaseId(case),
    };
    work.raise(minute(5), &raised(&[0, 1], 1)).expect("noted");
    work.raise(minute(6), &raised(&[1, 2], 2)).expect("noted");
    let case = |at: usize| work.told_in(&keys[at]).expect("read");
    assert_eq!(
        [case(0), case(1), case(2)],
        [1, 1, 2].map(|id| Some(CaseId(id)))
    );
    assert_eq!(work.told_by(CaseId(3)).expect("read"), None);
}
