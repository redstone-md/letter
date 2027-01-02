//! The keys of the whole window.

use std::{sync::Arc, thread::sleep, time::Duration};

use gpui::{Entity, TestAppContext, VisualTestContext, prelude::*};
use letter_settings::{MailMode, Settings};

mod acts;
mod answering_ahead;
mod arriving;
mod asking;
mod deciding_ahead;
mod foot;
mod letters;
mod list_waits;
mod meetings;
mod newsletters;
mod planned;
mod replies;
mod room;
mod rules;
pub(crate) mod steady;
mod unclear;
mod waits;
mod welcome;

use super::{Workspace, key_guard::BURST};
use crate::{
    app::{keys::bind_keys, presence::FileTrouble, services::Services},
    session::{Page, Session},
};

pub(crate) fn open(cx: &mut TestAppContext) -> (Entity<Session>, &mut VisualTestContext) {
    // The network runtime wakes tasks from its own threads.
    cx.executor().allow_parking();
    let settings = Settings::default();
    let services = Services::demo(&settings).expect("sample mail");
    cx.update(bind_keys);
    let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
    let shown = session.clone();
    let (_, window) = cx.add_window_view(|window, cx| Workspace::new(shown, window, cx));
    (session, window)
}

/// Acts are written down by a thread of their own, and their news come back
/// through the runtime.
pub(crate) fn settle(session: &Entity<Session>, cx: &mut VisualTestContext) {
    for _ in 0..5 {
        let line = session.read_with(cx, |session, _| session.services.dispatch.line.add(|| ()));
        futures::executor::block_on(line).expect("the line goes on");
        sleep(Duration::from_millis(20));
        cx.run_until_parked();
    }
}

/// Once the caretaker has judged everything and the board shows it.
pub(crate) fn settle_board(session: &Entity<Session>, cx: &mut VisualTestContext) {
    let shown = |session: &Session| {
        let board = &session.attention.board;
        let cases = board.needs_me.iter().map(|case| case.id);
        let unclear = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
        let unclear = unclear.map(|row| row.key.clone());
        (cases.collect::<Vec<_>>(), unclear.collect::<Vec<_>>())
    };
    let mut before = None;
    for _ in 0..50 {
        session.update(cx, |session, cx| {
            session.services.desk.catch_up().expect("caught up");
            session.reload_board(cx);
        });
        settle(session, cx);
        let now = session.read_with(cx, |session, _| shown(session));
        if before.replace(now.clone()) == Some(now) {
            return;
        }
    }
    panic!("the board never comes to rest");
}

/// Waits for what the threads of a slow computer still bring.
pub(crate) fn wait_for(
    session: &Entity<Session>,
    cx: &mut VisualTestContext,
    is_there: impl Fn(&Session) -> bool,
) {
    for _ in 0..50 {
        settle(session, cx);
        if session.read_with(cx, |session, _| is_there(session)) {
            return;
        }
    }
}

#[gpui::test]
fn every_page_is_left_with_the_same_two_keys(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let pages = [
        Page::Unclear,
        Page::Later,
        Page::Mail,
        Page::Accounts,
        Page::AddAccount,
        Page::Settings,
    ];
    for page in pages {
        session.update(cx, |session, cx| session.go_to(page, cx));
        cx.run_until_parked();
        // Quicker keys would belong to a password that was typed beside its field.
        sleep(BURST + BURST / 4);
        cx.simulate_keystrokes("g n");
        session.read_with(cx, |session, _| {
            assert_eq!(session.page, Page::Now, "from {page:?}");
        });
    }
}

/// A search leads back to where it began.
#[gpui::test]
fn a_search_ends_on_the_page_where_it_began(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| session.go_to(Page::Later, cx));
    cx.run_until_parked();

    session.update(cx, |session, cx| session.show_results("ticket", cx));
    cx.run_until_parked();

    session.update(cx, |session, cx| {
        assert_eq!(session.page, Page::Mail);
        assert!(session.mail.rows.len() > 0);
        session.end_search(cx);
        assert_eq!(session.page, Page::Later);
        assert!(session.mail.query.is_empty());
    });
}

/// The Messenger shows no words of a search, so its chats are all there.
#[gpui::test]
fn the_messenger_is_not_narrowed_by_an_old_search(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| {
        session.show_results("nothing has this", cx)
    });
    cx.run_until_parked();
    session.update(cx, |session, cx| session.set_mode(MailMode::Messenger, cx));
    cx.run_until_parked();
    session.read_with(cx, |session, _| {
        assert!(!session.is_search());
        assert!(!session.mail.chats.is_empty());
    });
}

/// The arrows went through the list that was shown before the search.
#[gpui::test]
fn a_found_mail_stands_among_all_that_was_found(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| session.show_results("ticket", cx));
    cx.run_until_parked();
    let found: Vec<_> = session.update(cx, |session, cx| {
        let rows = &session.mail.rows;
        let found = (0..rows.len()).filter_map(|at| rows.id_at(at)).collect();
        session.end_search(cx);
        session.go_to(Page::Now, cx);
        found
    });
    cx.run_until_parked();

    session.update(cx, |session, cx| {
        session.open_result(found[1], "ticket", cx)
    });
    cx.run_until_parked();
    session.update(cx, |session, cx| {
        assert!(session.mail.is_reading);
        assert_eq!(session.position(found[1]), Some(1));
        assert_eq!(session.mail.rows.len(), found.len());
        session.close_reader(cx);
        assert_eq!((session.page, session.is_search()), (Page::Mail, true));
        session.end_search(cx);
        assert_eq!(session.page, Page::Now);
    });
}

#[gpui::test]
fn each_fault_of_a_file_stands_until_it_was_closed(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| {
        session.tell_trouble(FileTrouble::MailLost, cx);
        session.tell_trouble(FileTrouble::WorkBroken, cx);
        session.inform("Archived", cx);
        for trouble in [FileTrouble::MailLost, FileTrouble::WorkBroken] {
            session.dismiss_notice(cx);
            let shown = session.notice.as_ref().map(|notice| notice.text.clone());
            assert_eq!(shown, Some(trouble.words()));
        }
        session.dismiss_notice(cx);
        assert_eq!(session.notice, None);
    });
}

/// Seen in a first hour: Mail and Now opened in the middle of their lists.
#[gpui::test]
fn a_page_begins_at_its_top_and_keeps_its_place_under_a_mail(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    cx.run_until_parked();
    let visits = |cx: &mut VisualTestContext| session.read_with(cx, |session, _| session.visits);
    let before = visits(cx);

    session.update(cx, |session, cx| {
        let id = session.mail.rows.id_at(1).expect("a mail");
        session.open_message(id, cx);
        session.close_reader(cx);
    });
    assert_eq!(visits(cx), before);

    settle(&session, cx);
    // In one step: a case that Letter closes meanwhile takes the cursor along.
    session.update(cx, |session, cx| {
        session.go_to(Page::Now, cx);
        let first = session.attention_items().into_iter().next();
        assert!(first.is_some());
        assert_eq!(session.attention.cursor, first);
    });
    assert!(visits(cx) > before);
}
