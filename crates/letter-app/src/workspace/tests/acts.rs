//! What the user does and takes back, through the whole session.

use std::{cell::Cell, rc::Rc, sync::mpsc};

use letter_attention::{Ledger, Place};
use letter_mail::{Address, Draft, FolderRole, MailChange, MailScope, MessageId, OutboxLog};

use super::*;
use crate::{
    app::triage::Command,
    bulk::BulkAct,
    session::writing::{FollowUp, Letter, Sending, Slot, Waiting},
    shared::plural::plural,
};

/// The newest mails of all inboxes, and those of them that belong to a case.
fn inbox(session: &Session) -> (Vec<MessageId>, Vec<MessageId>) {
    let role = FolderRole::Inbox;
    let scope = MailScope::Role {
        account: None,
        role,
    };
    let rows = session.services.store.list(&scope, 500).expect("the inbox");
    let has_case = |row: &&letter_mail::MessageSummary| {
        let case = session.services.work.case_of(&row.key).expect("the cases");
        case.is_some_and(|case| case.state == letter_attention::CaseState::NeedsMe)
    };
    let cases = rows.iter().filter(has_case).map(|row| row.id).collect();
    (rows.iter().map(|row| row.id).collect(), cases)
}

fn is_there(session: &Session, id: MessageId) -> bool {
    inbox(session).0.contains(&id)
}

/// Undo of an act that still waits for its turn takes it back all the same.
#[gpui::test]
fn an_act_is_taken_back_before_it_is_written(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let (go_on, wait) = mpsc::channel::<()>();
    let id = session.update(cx, |session, cx| {
        let id = inbox(session).0[0];
        let _held = session.services.dispatch.line.add(move || wait.recv());
        session.move_by_id(id, FolderRole::Archive, cx);
        session.undo(cx);
        id
    });
    go_on.send(()).expect("the line waits");
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(is_there(session, id));
        let words = BulkAct::from(MailChange::Move(FolderRole::Archive)).undone(1);
        let shown = session.notice.as_ref().map(|notice| notice.text.clone());
        assert_eq!(shown, Some(words), "the bar names what came back");
    });
}

/// Thousands of mails take seconds to come back. That is said at once, and a
/// second press in that time does not take back what was done before.
#[gpui::test]
fn a_large_undo_is_told_at_once_and_happens_once(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let shown = |session: &Session| session.notice.as_ref().map(|it| it.text.clone());
    let archive = || BulkAct::from(MailChange::Move(FolderRole::Archive));
    let (first, many) = session.update(cx, |session, cx| {
        let (mut ids, _) = inbox(session);
        let first = ids.remove(0);
        session.carry_out(archive(), vec![first].into(), cx);
        let many: Vec<_> = ids.iter().copied().cycle().take(250).collect();
        session.carry_out(archive(), many.into(), cx);
        (first, ids)
    });
    settle(&session, cx);
    let (go_on, wait) = mpsc::channel::<()>();
    session.update(cx, |session, cx| {
        assert!(!is_there(session, first) && !is_there(session, many[0]));
        let _held = session.services.dispatch.line.add(move || wait.recv());
        session.undo(cx);
        let words = plural("bulk.bringing_back", 250);
        assert_eq!(shown(session), Some(words.clone()));
        session.undo(cx);
        assert_eq!(shown(session), Some(words));
    });
    go_on.send(()).expect("the line waits");
    settle(&session, cx);
    session.update(cx, |session, cx| {
        assert!(many.iter().all(|id| is_there(session, *id)));
        assert!(!is_there(session, first), "only the last act came back");
        let words = archive().undone(1);
        let (what, _) = words.split_once(':').expect("what came back");
        assert!(shown(session).is_some_and(|shown| shown.starts_with(what)));
        session.undo(cx);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| assert!(is_there(session, first)));
}

/// A letter that is taken back opens again with what was chosen for it.
#[gpui::test]
fn a_letter_comes_back_with_its_wish(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.read_with(cx, |session, cx| assert!(!session.is_writing(cx)));
    settle(&session, cx);
    let wish = FollowUp::Wait {
        what: Waiting::Letter,
        until: chrono::DateTime::from_timestamp(1_900_000_000, 0).expect("a date"),
    };
    session.update(cx, |session, cx| {
        let draft = Draft {
            to: Address::parse_list("ann@example.org"),
            subject: "Offer".into(),
            body: "Four hundred?".into(),
            ..Draft::default()
        };
        let letter = Letter {
            account: session.accounts[0].id.clone(),
            answers: None,
            draft,
            files: Vec::new(),
            follow_up: Some(wish.written()),
            plan: None,
        };
        let sending = Sending::NewMail;
        session.post(letter, Slot::default(), sending, cx, |is_posted, _| {
            assert!(is_posted);
        });
    });
    settle(&session, cx);
    let kept = |session: &Session| {
        let unsent = OutboxLog::unsent(session.services.work.as_ref());
        unsent.expect("the outbox")
    };
    session.update(cx, |session, cx| {
        assert_eq!(kept(session).len(), 1);
        session.undo(cx);
        // The composer takes both as soon as it is drawn.
        cx.observe_self(|session, _| {
            if session.writing.to_open.is_some() {
                assert!(session.writing.wish.is_some());
            }
        })
        .detach();
    });
    settle(&session, cx);
    session.read_with(cx, |session, cx| {
        assert!(kept(session).is_empty());
        assert_eq!(session.page, Page::Compose);
        assert!(session.writing.in_composer.is_some());
        assert!(session.is_writing(cx));
    });
}

#[gpui::test]
fn one_undo_takes_back_ten_decisions(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let standing = |session: &Session| {
        let journal = session.services.work.journal(1_000).expect("the journal");
        let standing = journal.iter().filter(|line| line.undone_at.is_none());
        standing.count()
    };
    let before = session.update(cx, |session, cx| {
        let before = standing(session);
        let (mails, cases) = inbox(session);
        let mut free = mails.into_iter().filter(|id| !cases.contains(id));
        let ten: Vec<_> = free.by_ref().take(10).collect();
        session.decide_planned(&ten, &Command::StayVisible, cx);
        before
    });
    settle(&session, cx);
    session.update(cx, |session, cx| {
        assert!(standing(session) >= before + 10);
        session.undo(cx);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| assert_eq!(standing(session), before));
}

/// What waits for the user stays where it is, unless its line is ticked.
#[gpui::test]
fn a_plan_leaves_open_cases_alone(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let (all, cases) = session.update(cx, |session, cx| {
        let (all, cases) = inbox(session);
        assert!(!cases.is_empty(), "the sample mail has an open case");
        let act = BulkAct::from(MailChange::Move(FolderRole::Archive));
        session.ask_about(act, all.clone().into(), cx);
        (all, cases)
    });
    settle(&session, cx);
    session.update(cx, |session, cx| session.accept_plan(cx));
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        let (left, _) = inbox(session);
        assert!(left.len() < all.len());
        assert!(cases.iter().all(|case| left.contains(case)));
    });
}

/// The list was read before the mail was judged again, and showed it once more.
#[gpui::test]
fn a_mail_that_is_no_spam_stays_away_from_spam(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let (account, place) = (None, Place::Spam);
    let spam = MailScope::Place { account, place };
    let id = session.update(cx, |session, cx| {
        let rows = session.services.store.list(&spam, 1).expect("the spam");
        session.go_to(Page::Mail, cx);
        session.open_scope(spam, cx);
        rows[0].id
    });
    settle(&session, cx);
    let early = Rc::new(Cell::new(false));
    // Whoever judges on his own would often be quicker than the list.
    let desk = session.read_with(cx, |session, _| session.services.desk.clone());
    let _way = desk.affected.make_way();
    let seen = early.clone();
    let _watch = cx.update(|_, cx| {
        cx.observe(&session, move |session, cx| {
            let session = session.read(cx);
            let place = session.services.store.place_of(id).expect("a place");
            let is_listed = !session.mail.moves.hides(id);
            if session.mail.moves.is_own(id) && is_listed && place == Place::Spam {
                seen.set(true);
            }
        })
    });
    session.update(cx, |session, cx| {
        assert!(session.position(id).is_some());
        session.open_message(id, cx);
        session.decide_current(Command::NotSpam, cx);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(!early.get(), "listed before it was judged");
        assert_eq!(session.position(id), None);
    });
}
