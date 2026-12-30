//! Leaving a newsletter: shown first, sent after the click, taken back whole.

use chrono::Utc;
use letter_core::Place;
use letter_mail::{MessageId, UnsubscribeState};

use super::*;

/// The newest issue of a newsletter that stands in sight.
fn an_issue(session: &Session) -> MessageId {
    let groups = session.group_reader().read(Utc::now()).expect("the groups");
    let mut newsletters = groups.newsletters.iter();
    let visible = newsletters.find(|group| place(session, group.newest) != Place::Quiet);
    visible.expect("a visible newsletter").newest
}

/// Once everything was judged again that a decision reaches.
fn place(session: &Session, id: MessageId) -> Place {
    session.services.desk.catch_up().expect("caught up");
    let rows = session.services.store.rows_of(&[id]).expect("a row");
    rows[0].place
}

/// The caretaker may be judging it at this moment.
fn assert_comes_to(session: &Session, id: MessageId, expected: Place) {
    for _ in 0..100 {
        if place(session, id) == expected {
            return;
        }
        sleep(Duration::from_millis(50));
    }
    assert_eq!(place(session, id), expected);
}

fn states(session: &Session) -> Vec<UnsubscribeState> {
    let wishes = session.services.dispatch.unsubscriber.wishes();
    let wishes = wishes.expect("the wishes").into_iter();
    wishes.map(|wish| wish.state).collect()
}

/// The caretaker shares the way to the files and may be busy.
fn assert_states(
    session: &Entity<Session>,
    expected: &[UnsubscribeState],
    cx: &mut VisualTestContext,
) {
    let read = |cx: &mut VisualTestContext| session.read_with(cx, |session, _| states(session));
    for _ in 0..50 {
        settle(session, cx);
        if read(cx) == expected {
            return;
        }
    }
    assert_eq!(read(cx), expected);
}

/// Goes the way of the keys: the sheet, and Enter for its answer.
fn leave(session: &Entity<Session>, id: MessageId, cx: &mut VisualTestContext) {
    session.update(cx, |session, cx| session.ask_to_leave(id, cx));
    settle(session, cx);
    session.read_with(cx, |session, _| assert!(states(session).is_empty()));
    sleep(BURST + BURST / 4);
    cx.simulate_keystrokes("enter");
}

#[gpui::test]
fn undo_takes_back_the_request_and_the_quiet(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let id = session.read_with(cx, |session, _| an_issue(session));
    let before = session.read_with(cx, |session, _| place(session, id));

    leave(&session, id, cx);
    assert_states(&session, &[UnsubscribeState::Held], cx);
    // At once: the time for undo runs on a busy computer too.
    session.update(cx, |session, cx| session.undo(cx));
    assert_states(&session, &[], cx);
    session.read_with(cx, |session, _| assert_comes_to(session, id, before));
}

#[gpui::test]
fn a_newsletter_that_was_left_is_quiet(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let id = session.read_with(cx, |session, _| an_issue(session));
    leave(&session, id, cx);
    settle(&session, cx);
    session.read_with(cx, |session, _| assert_comes_to(session, id, Place::Quiet));
}
