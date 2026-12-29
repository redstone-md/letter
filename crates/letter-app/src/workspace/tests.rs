//! The keys of the whole window.

use std::{collections::HashSet, sync::Arc, thread::sleep};

use gpui::{Entity, TestAppContext, VisualTestContext, prelude::*, px, size};
use letter_mail::{FolderRole, MessageState, MimeParser, ReadStage};
use letter_settings::{MailMode, Settings};

use super::{Workspace, key_guard::BURST};
use crate::{
    app::{keys::bind_keys, presence::FileTrouble, services::Services},
    session::{Page, Session, seeing::LOOKED_AT},
};

fn open(cx: &mut TestAppContext) -> (Entity<Session>, &mut VisualTestContext) {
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

/// The keys from a search to a mail and back to where it began.
#[gpui::test]
fn a_search_opens_its_first_row_and_leads_back(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| session.go_to(Page::Later, cx));
    cx.run_until_parked();
    sleep(BURST + BURST / 4);

    session.update(cx, |session, cx| {
        session.prepare_search(cx);
        session.search("ticket", cx);
        session.open_first_found(cx);
    });
    cx.run_until_parked();

    session.update(cx, |session, cx| {
        let rows = &session.mail.messages;
        let threads: HashSet<_> = rows.iter().map(|row| &row.thread_key).collect();
        assert!(!rows.is_empty() && threads.len() == rows.len());
        assert_eq!(session.mail.cursor, Some(rows[0].id));
        assert!(session.mail.is_reading);
        session.end_search(cx);
        assert_eq!(session.page, Page::Later);
    });
}

#[gpui::test]
fn each_fault_of_a_file_stands_until_it_was_closed(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| {
        session.tell_trouble(FileTrouble::MailLost);
        session.tell_trouble(FileTrouble::WorkBroken);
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

/// Reading marks mail on the server, so a chat must not mark what nobody saw.
#[gpui::test]
fn only_mail_that_stood_on_the_screen_counts_as_read(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    cx.simulate_resize(size(px(1200.), px(700.)));
    cx.update(|window, _| window.activate_window());
    let account = Services::demo_accounts().remove(0).id;
    let key = "monitor@alerts.example";
    session.update(cx, |session, cx| {
        let store = &session.services.store;
        let inbox = store.folder_with_role(&account, FolderRole::Inbox);
        let inbox = inbox.expect("an inbox").id;
        for number in 1..=60 {
            let raw = format!(
                "From: {key}\r\nDate: Mon, 7 Dec 2026 10:{:02}:00 +0000\r\n\
                 Message-ID: <{number}@alerts.example>\r\nSubject: Alert {number}\r\n\r\nText\r\n",
                number % 60
            );
            let mail = MimeParser.parse(raw.as_bytes(), None, ReadStage::Complete);
            let mail = mail.expect("a mail");
            let state = MessageState::default();
            let added = store.insert_message(&account, inbox, &mail, state);
            added.expect("stored").expect("a new mail");
        }
        session.set_mode(MailMode::Messenger, cx);
        session.show(Page::Mail, cx);
        let chats = session.services.store.chats(Some(&account), 100);
        let mut chats = chats.expect("read").into_iter();
        let chat = chats.find(|chat| chat.key == key).expect("a chat");
        session.open_chat(chat, cx);
    });
    let unread = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| {
            let chat = session.services.store.chat(&account, key).expect("read");
            chat.iter().filter(|mail| !mail.state.seen).count()
        })
    };
    cx.run_until_parked();
    assert_eq!(unread(cx), 60, "a glance is not enough");

    cx.executor().advance_clock(LOOKED_AT * 2);
    cx.run_until_parked();

    let left = unread(cx);
    assert!((30..60).contains(&left), "{left} of 60 are unread");
}
