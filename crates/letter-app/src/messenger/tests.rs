//! Reading marks mail on the server, so a chat must not mark what nobody saw.

use gpui::{
    Entity, ListAlignment, ListState, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    div, list, point, prelude::*, px, size,
};
use letter_core::AccountId;
use letter_mail::{FolderRole, MessageState, MimeParser, ReadStage};
use letter_settings::MailMode;

use crate::{
    app::services::Services,
    session::{Page, Session, seeing::LOOKED_AT},
    shared::ui::SmoothScroll,
    workspace::tests::{open, settle},
};

const KEY: &str = "monitor@alerts.example";

/// A chat of 60 unread mails; the last `bare` are known by their headers only.
fn open_chat(
    bare: usize,
    cx: &mut TestAppContext,
) -> (AccountId, Entity<Session>, &mut VisualTestContext) {
    let (session, cx) = open(cx);
    cx.simulate_resize(size(px(1200.), px(700.)));
    cx.update(|window, _| window.activate_window());
    let account = Services::demo_accounts().remove(0).id;
    session.update(cx, |session, cx| {
        let store = &session.services.store;
        let inbox = store.folder_with_role(&account, FolderRole::Inbox);
        let inbox = inbox.expect("an inbox").id;
        for number in 0..60 {
            let head = format!(
                "From: {KEY}\r\nDate: Mon, 7 Dec 2026 10:{number:02}:00 +0000\r\n\
                 Message-ID: <{number}@alerts.example>\r\nSubject: Alert {number}\r\n\r\n"
            );
            let (raw, stage) = if number + bare < 60 {
                (head + "Text\r\n", ReadStage::Complete)
            } else {
                (head, ReadStage::Headers)
            };
            let mail = MimeParser.parse(raw.as_bytes(), None, stage);
            let mail = mail.expect("a mail");
            let state = MessageState {
                stage,
                ..MessageState::default()
            };
            let added = store.insert_message(&account, inbox, &mail, state);
            added.expect("stored").expect("a new mail");
        }
        session.set_mode(MailMode::Messenger, cx);
        session.show(Page::Mail, cx);
        let chats = session.services.store.chats(Some(&account), 100);
        let mut chats = chats.expect("read").into_iter();
        let chat = chats.find(|chat| chat.key == KEY).expect("a chat");
        session.open_chat(chat, cx);
    });
    (account, session, cx)
}

fn unread(account: &AccountId, session: &Entity<Session>, cx: &VisualTestContext) -> usize {
    session.read_with(cx, |session, _| {
        let chat = session.services.store.chat(account, KEY).expect("read");
        chat.iter().filter(|mail| !mail.state.seen).count()
    })
}

fn look(session: &Entity<Session>, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(LOOKED_AT * 2);
    cx.run_until_parked();
    settle(session, cx);
}

#[gpui::test]
fn only_mail_that_stood_on_the_screen_counts_as_read(cx: &mut TestAppContext) {
    let (account, session, cx) = open_chat(0, cx);
    cx.run_until_parked();
    assert_eq!(unread(&account, &session, cx), 60, "a glance is not enough");

    look(&session, cx);

    let left = unread(&account, &session, cx);
    assert!((30..60).contains(&left), "{left} of 60 are unread");
}

#[gpui::test]
fn mail_without_its_text_does_not_count_as_read(cx: &mut TestAppContext) {
    let (account, session, cx) = open_chat(60, cx);

    look(&session, cx);

    assert_eq!(unread(&account, &session, cx), 60);
}

/// Lets the frames of a movement pass.
fn glide(cx: &mut VisualTestContext) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
}

/// A list that stands at its end used to fall back there after every small step.
#[gpui::test]
fn the_wheel_leaves_the_end_of_a_chat(cx: &mut TestAppContext) {
    struct Rows(ListState, SmoothScroll);

    impl Render for Rows {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let rows = list(self.0.clone(), |_, _, _| {
                div().h(px(40.)).into_any_element()
            });
            div()
                .w(px(300.))
                .h(px(400.))
                .child(self.1.wrap(rows.size_full()))
        }
    }

    let state = ListState::new(100, ListAlignment::Bottom, px(200.));
    let rows = state.clone();
    let (_, cx) = cx.add_window_view(|_, _| {
        let smooth = SmoothScroll::list(&rows);
        Rows(rows, smooth)
    });
    cx.run_until_parked();
    let turn = |lines: f32, cx: &mut VisualTestContext| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Lines(point(0., lines)),
            ..ScrollEvent::default()
        });
        glide(cx);
        state.logical_scroll_top().item_ix
    };

    let first = turn(3., cx);
    assert!((85..90).contains(&first), "stands at row {first}");
    assert!(turn(30., cx) < first - 5);
}

#[gpui::test]
fn page_up_shows_earlier_mail_of_a_chat(cx: &mut TestAppContext) {
    let (account, session, cx) = open_chat(0, cx);
    look(&session, cx);
    let before = unread(&account, &session, cx);

    cx.simulate_keystrokes("pageup");
    glide(cx);
    look(&session, cx);

    let after = unread(&account, &session, cx);
    assert!(after < before, "{after} of {before} are unread");
}
