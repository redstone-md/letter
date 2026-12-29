//! The keys of the whole window.

use std::{sync::Arc, thread::sleep, time::Duration};

use gpui::{Entity, TestAppContext, VisualTestContext, prelude::*};
use letter_settings::Settings;

mod acts;
mod letters;
mod rules;
mod unclear;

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

    sleep(BURST + BURST / 4);
    cx.simulate_keystrokes("g n");
    assert!(visits(cx) > before);
    session.read_with(cx, |session, _| {
        let first = session.attention_items().into_iter().next();
        assert_eq!(session.attention.cursor, first);
    });
}
