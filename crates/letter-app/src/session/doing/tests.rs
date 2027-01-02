use std::{sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{Entity, TestAppContext, prelude::*};
use letter_accounts::AccountId;
use letter_mail::{
    AccountState, Failure, FailureKind, FolderHealth, FolderRole, Progress, SyncEvent,
};
use letter_settings::Settings;

use super::*;
use crate::{app::services::Services, session::mailbox::LATELY, shared::patience::SILENCE};

/// Twelve mailboxes that nobody has read yet.
pub(super) fn twelve(cx: &mut TestAppContext) -> (Entity<Session>, Vec<AccountId>) {
    cx.executor().allow_parking();
    let settings = Settings::default();
    let services = Services::demo(&settings).expect("sample mail");
    let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
    let ids: Vec<_> = (0..12)
        .map(|number| AccountId::from_address(&format!("box{number}@example.com")))
        .collect();
    session.update(cx, |session, _| {
        let sample = session.accounts[0].clone();
        let accounts = ids.iter().map(|id| letter_accounts::Account {
            id: id.clone(),
            ..sample.clone()
        });
        session.accounts = accounts.collect();
        let mailboxes = ids.iter().map(|id| (id.clone(), read_at(id, None)));
        session.health.mailboxes = mailboxes.collect();
        session.attention.judging = Judging::default();
    });
    (session, ids)
}

pub(super) fn inbox(
    id: &AccountId,
    last_ok: Option<DateTime<Utc>>,
    failure: Option<FailureKind>,
) -> FolderHealth {
    FolderHealth {
        account: id.clone(),
        remote_name: "INBOX".into(),
        role: FolderRole::Inbox,
        last_ok,
        failing_since: failure.map(|_| Utc::now() - TimeDelta::hours(1)),
        failure: failure.map(|kind| Failure {
            kind,
            detail: String::new(),
        }),
        next_try: None,
    }
}

pub(super) fn read_at(id: &AccountId, at: Option<DateTime<Utc>>) -> Mailbox {
    Mailbox::new(vec![inbox(id, at, None)], Utc::now())
}

pub(super) fn hear(session: &Entity<Session>, event: SyncEvent, cx: &mut TestAppContext) {
    session.update(cx, |session, cx| session.hear_sync(&event, Utc::now(), cx));
}

pub(super) fn answer(id: &AccountId) -> SyncEvent {
    SyncEvent::Health(inbox(id, Some(Utc::now()), None))
}

fn headline_of(session: &Entity<Session>, cx: &TestAppContext) -> Option<Work> {
    session.read_with(cx, |session, _| headline(session, None))
}

pub(super) fn round_of(session: &Entity<Session>, cx: &TestAppContext) -> (u64, u64) {
    session.read_with(cx, |session, _| {
        (session.check.answered(), session.check.asked())
    })
}

#[gpui::test]
fn a_round_counts_answers_and_faults_and_ends_with_the_last(cx: &mut TestAppContext) {
    let (session, ids) = twelve(cx);
    // A reading that began before somebody asked.
    hear(&session, SyncEvent::Started(ids[3].clone()), cx);
    session.update(cx, |session, _| session.check.ask(ids.clone()));
    for id in &ids[..3] {
        hear(&session, answer(id), cx);
    }
    // Its end belongs to that reading, its fault answers everybody.
    hear(&session, SyncEvent::Finished(ids[3].clone()), cx);
    assert_eq!(round_of(&session, cx), (3, 12));
    let refused = inbox(&ids[3], None, Some(FailureKind::PasswordRefused));
    hear(&session, SyncEvent::Health(refused), cx);
    assert_eq!(round_of(&session, cx), (4, 12));

    // Another folder is no answer, a pass without an inbox is one.
    let spam = FolderHealth {
        role: FolderRole::Spam,
        ..inbox(&ids[4], Some(Utc::now()), None)
    };
    hear(&session, SyncEvent::Health(spam), cx);
    assert_eq!(round_of(&session, cx), (4, 12));
    hear(&session, SyncEvent::Started(ids[4].clone()), cx);
    hear(&session, SyncEvent::Finished(ids[4].clone()), cx);
    assert_eq!(round_of(&session, cx), (5, 12));

    session.update(cx, |session, _| session.forget_check(&ids[5]));
    for id in &ids[6..] {
        assert!(headline_of(&session, cx).is_some_and(|work| work.is_going()));
        hear(&session, answer(id), cx);
    }
    assert_eq!(round_of(&session, cx), (0, 0));
    assert_eq!(headline_of(&session, cx), None);
}

#[gpui::test]
fn what_workers_do_all_day_begins_no_round(cx: &mut TestAppContext) {
    let (session, ids) = twelve(cx);
    let now = Utc::now();
    session.update(cx, |session, _| {
        let boxes = &mut session.health.mailboxes;
        let usual = read_at(&ids[0], Some(now - TimeDelta::minutes(9)));
        boxes.insert(ids[0].clone(), usual);
        let old = Some(now - TimeDelta::days(1));
        let dead = inbox(&ids[1], old, Some(FailureKind::Timeout));
        boxes.insert(ids[1].clone(), Mailbox::new(vec![dead], now));
        let slept = read_at(&ids[2], Some(now - LATELY - TimeDelta::minutes(1)));
        boxes.insert(ids[2].clone(), slept);
    });
    for id in &ids[..2] {
        hear(&session, SyncEvent::Started(id.clone()), cx);
        assert_eq!(round_of(&session, cx), (0, 0), "{id}");
    }
    // After a sleep, and in the first minute of a new mailbox.
    for id in &ids[2..4] {
        hear(&session, SyncEvent::Started(id.clone()), cx);
    }
    assert_eq!(round_of(&session, cx), (0, 2));
}

#[gpui::test]
fn a_silent_round_gives_way_and_comes_back_with_the_next_word(cx: &mut TestAppContext) {
    let (session, ids) = twelve(cx);
    for id in &ids {
        hear(&session, SyncEvent::Started(id.clone()), cx);
    }
    for id in &ids[1..] {
        hear(&session, answer(id), cx);
    }
    session.update(cx, |session, _| session.attention.judging.tell(1240));
    let kind = |cx: &TestAppContext| headline_of(&session, cx).map(|work| work.kind);
    assert_eq!(kind(cx), Some(Kind::Check));

    cx.executor()
        .advance_clock(SILENCE + Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(kind(cx), Some(Kind::Judging));
    let silent = session.read_with(cx, |session, _| {
        let all = doing(session).into_iter();
        let silent = all.filter(|work| work.standing == Standing::Silent);
        silent.map(|work| work.account).collect::<Vec<_>>()
    });
    assert_eq!(silent, [None, Some(ids[0].clone())]);

    session.update(cx, |session, _| session.attention.judging.tell(0));
    let work = headline_of(&session, cx).expect("the silent round");
    assert_eq!(work.standing, Standing::Silent);
    hear(&session, answer(&ids[0]), cx);
    assert_eq!(kind(cx), None);
}

#[gpui::test]
fn works_stand_in_one_order_and_only_what_goes_on_is_counted(cx: &mut TestAppContext) {
    let (session, ids) = twelve(cx);
    let now = Utc::now();
    let progress = |read, total, is_over| Progress {
        read,
        total,
        is_over,
    };
    let old = |work: Option<Work>| work.map(|it| (it.kind, it.done, it.total));
    session.update(cx, |session, _| {
        for (id, mailbox) in &mut session.health.mailboxes {
            *mailbox = read_at(id, Some(now));
        }
        let boxes = &mut session.health.mailboxes;
        for (at, it) in [
            (0, progress(50, 200, false)),
            (1, progress(300, 300, true)),
            (2, progress(10, 900, false)),
            (3, progress(10, 900, false)),
        ] {
            boxes.get_mut(&ids[at]).expect("a mailbox").progress = Some(it);
        }
        // Read enough for today.
        let paused = boxes.get_mut(&ids[2]).expect("a mailbox");
        paused.paused_until = Some(now + TimeDelta::hours(3));
        // Dead, whatever it had to read.
        boxes.get_mut(&ids[3]).expect("a mailbox").state = AccountState::NotRead {
            since: None,
            reason: FailureKind::Timeout,
        };
        assert_eq!(
            old(headline(session, None)),
            Some((Kind::History, 350, 500))
        );
        session.attention.judging.tell(80);
        session.attention.judging.tell(60);
    });
    let works = session.read_with(cx, |session, _| doing(session));
    let works: Vec<_> = works
        .iter()
        .map(|it| (it.kind, it.account.as_ref(), it.standing, it.done))
        .collect();
    let until = Some(now + TimeDelta::hours(3));
    assert_eq!(
        works,
        [
            (Kind::Check, Some(&ids[3]), Standing::Failed, 0),
            (Kind::Judging, None, Standing::Going, 20),
            (Kind::History, Some(&ids[0]), Standing::Going, 50),
            (Kind::History, Some(&ids[2]), Standing::Paused(until), 10),
        ]
    );

    session.update(cx, |session, _| {
        session.attention.judging.tell(0);
        // One more mailbox whose size nobody knows yet.
        let new = session
            .health
            .mailboxes
            .get_mut(&ids[4])
            .expect("a mailbox");
        new.progress = Some(progress(0, 0, false));
        assert_eq!(old(headline(session, None)), Some((Kind::History, 0, 0)));
        for at in [0, 4] {
            let mailbox = session
                .health
                .mailboxes
                .get_mut(&ids[at])
                .expect("a mailbox");
            mailbox.progress = Some(progress(200, 200, true));
        }
        // Only the one that is paused for the day is left.
        assert_eq!(headline(session, None), None);
    });
}

#[test]
fn the_total_of_judging_stays_at_the_highest_until_nothing_is_left() {
    let mut judging = Judging::default();
    let told = [120, 70, 110, 130, 30].map(|left| {
        judging.tell(left);
        judging.total
    });
    assert_eq!(told, [120, 120, 120, 130, 130]);
    judging.tell(0);
    assert!(!judging.is_going_on());
    judging.tell(40);
    assert_eq!(judging.total, 40);
}
