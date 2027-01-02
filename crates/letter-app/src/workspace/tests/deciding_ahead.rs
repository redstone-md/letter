//! Decisions about a mail that is still read from the store.

use letter_attention::ReturnItem;
use letter_mail::MessageId;

use super::{arriving::unread, *};
use crate::session::{
    MailRows,
    attention_state::{Asking, CaseRow},
};

/// A conversation with an open case that speaks of its second mail only.
fn beside_a_case(
    session: &Entity<Session>,
    cx: &mut VisualTestContext,
) -> (MessageId, CaseRow, MessageId) {
    let ids = unread(session, cx);
    session.read_with(cx, |session, _| {
        let store = &session.services.store;
        let mut threads = ids.iter().filter_map(|id| {
            let mail = store.message(*id).ok()?;
            store.thread(&mail.account, &mail.thread_key).ok()
        });
        let thread = threads.find(|thread| thread.len() > 1);
        let thread = thread.expect("a conversation");
        let case = CaseRow {
            keys: vec![thread[1].key.clone()],
            ..CaseRow::sample(4170)
        };
        let is_other = |id: &&MessageId| thread.iter().all(|mail| mail.id != **id);
        let other = ids.iter().find(is_other).expect("another mail");
        (thread[0].id, case, *other)
    })
}

/// Opens it with nothing but that case on the board.
fn open_with(
    session: &mut Session,
    id: MessageId,
    case: &CaseRow,
    cx: &mut gpui::Context<Session>,
) {
    let mut board = (*session.attention.board).clone();
    board.needs_me = vec![case.clone()];
    board.later.clear();
    session.attention.board = Arc::new(board);
    session.open_message(id, cx);
    assert!(session.mail.arriving.is_some());
}

#[gpui::test]
fn a_key_means_the_case_of_a_thread_that_is_on_its_way(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let (opened, case, other) = beside_a_case(&session, cx);
    let item = ReturnItem::Case(case.id);
    session.update(cx, |session, cx| {
        open_with(session, opened, &case, cx);
        session.ask_about_current(Asking::UntilWhen, cx);
    });
    cx.run_until_parked();
    session.update(cx, |session, _| {
        let asking = session.attention.asking.take();
        assert_eq!(asking.map(|it| it.item().clone()), Some(item));
    });

    // Done is not lost when the user goes on at once; a sheet would be about
    // a mail that is not open any more.
    let decided = session.update(cx, |session, cx| {
        session.close_reader(cx);
        session.forget_open();
        open_with(session, opened, &case, cx);
        session.finish_current(cx);
        session.ask_about_current(Asking::UntilWhen, cx);
        session.open_message(other, cx);
        session.attention.decided
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert_eq!(session.attention.decided, decided + 1);
        assert!(session.attention.asking.is_none());
        assert_eq!(session.mail.selected, Some(other));
    });
}

#[gpui::test]
fn a_mail_marked_as_unread_on_its_way_stays_unread(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let id = unread(&session, cx)[1];
    let is_seen = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| {
            let stored = session.services.store.message(id).expect("the mail");
            stored.state.seen
        })
    };
    for has_row in [true, false] {
        session.update(cx, |session, cx| {
            session.close_reader(cx);
            session.forget_open();
            session.open_message(id, cx);
        });
        settle(&session, cx);
        assert!(is_seen(cx));
        session.update(cx, |session, cx| {
            session.close_reader(cx);
            session.forget_open();
            if !has_row {
                session.mail.rows = MailRows::default();
            }
            session.open_message(id, cx);
            session.toggle_seen_of(id, cx);
        });
        settle(&session, cx);
        assert!(!is_seen(cx), "with a row: {has_row}");
        session.read_with(cx, |session, _| {
            let mut thread = session.mail.thread.iter();
            let open = thread.find(|mail| mail.id == id).expect("it is open");
            assert!(!open.state.seen);
        });
    }
}
