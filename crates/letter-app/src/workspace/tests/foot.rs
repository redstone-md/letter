//! The foot of the sidebar: it says what goes on and nothing moves by it.

use std::time::Duration;

use chrono::Utc;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use letter_accounts::AccountId;
use letter_mail::{Failure, FailureKind, FolderHealth, FolderRole, Progress, SyncEvent};

use super::{
    open, settle_board,
    steady::{Places, case_names},
};
use crate::{session::Session, shared::patience::SILENCE};

const FOOT: [&str; 4] = ["status", "synchronize", "settings", "fold-sidebar"];

fn hear(session: &Entity<Session>, event: SyncEvent, cx: &mut VisualTestContext) {
    session.update(cx, |session, cx| {
        session.hear_sync(&event, Utc::now(), cx);
        cx.notify();
    });
}

fn inbox(id: &AccountId, failure: Option<FailureKind>) -> SyncEvent {
    SyncEvent::Health(FolderHealth {
        account: id.clone(),
        remote_name: "INBOX".into(),
        role: FolderRole::Inbox,
        last_ok: failure.is_none().then(Utc::now),
        failing_since: failure.map(|_| Utc::now()),
        failure: failure.map(|kind| Failure {
            kind,
            detail: String::new(),
        }),
        next_try: None,
    })
}

/// Mailboxes as they are before the first answer.
fn never_read(session: &Entity<Session>, cx: &mut VisualTestContext) -> Vec<AccountId> {
    session.update(cx, |session, _| {
        for mailbox in session.health.mailboxes.values_mut() {
            mailbox.folders.clear();
        }
        session.accounts.iter().map(|it| it.id.clone()).collect()
    })
}

fn begin(session: &Entity<Session>, cx: &mut VisualTestContext) -> Vec<AccountId> {
    let ids = never_read(session, cx);
    for id in &ids {
        hear(session, SyncEvent::Started(id.clone()), cx);
    }
    ids
}

fn wait(time: Duration, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

fn is_turning(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("working").is_some()
}

const SOON: Duration = Duration::from_millis(500);

fn stands_still(cx: &mut VisualTestContext) {
    // The bar arrives first, and that ends.
    for _ in 0..40 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        wait(Duration::from_millis(16), cx);
    }
    for _ in 0..3 {
        wait(SOON, cx);
        assert!(!is_turning(cx));
        assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
    }
}

#[gpui::test]
fn no_work_moves_anything(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    cx.simulate_resize(size(px(1400.), px(900.)));
    session.update(cx, Session::lay_rows);
    for is_folded in [false, true] {
        session.update(cx, |session, cx| {
            session.change_settings(cx, |settings| {
                settings.appearance.narrow_sidebar = is_folded
            });
        });
        wait(SOON, cx);
        let names = case_names(&session, cx).into_iter();
        let names = names.chain(FOOT.map(str::to_owned));
        let places = Places::of(cx, names.collect::<Vec<_>>());

        let ids = begin(&session, cx);
        wait(SOON, cx);
        assert!(is_turning(cx));
        assert!(cx.debug_bounds("progress-bar").is_some());
        places.stand_after("the beginning of a check", cx);
        hear(&session, inbox(&ids[0], None), cx);
        places.stand_after("an answer", cx);
        wait(SILENCE, cx);
        assert!(!is_turning(cx));
        places.stand_after("silence", cx);
        for id in &ids {
            hear(&session, inbox(id, None), cx);
        }
        wait(SOON, cx);
        places.stand_after("the last answer", cx);

        for left in [1240, 400, 900, 0] {
            session.update(cx, |session, cx| {
                session.attention.judging.tell(left);
                cx.notify();
            });
            wait(SOON, cx);
            places.stand_after("a step of judging", cx);
        }
        for (read, total, is_over) in [(0, 0, false), (10, 900, false), (900, 900, true)] {
            let progress = SyncEvent::Progress {
                account: ids[0].clone(),
                progress: Progress {
                    read,
                    total,
                    is_over,
                },
            };
            hear(&session, progress, cx);
            wait(SOON, cx);
            places.stand_after("a step of older mail", cx);
        }
    }
}

#[gpui::test]
fn nothing_turns_when_a_round_is_over(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    for failure in [None, Some(FailureKind::PasswordRefused)] {
        let ids = begin(&session, cx);
        wait(SOON, cx);
        assert!(is_turning(cx));
        for id in &ids {
            hear(&session, inbox(id, failure), cx);
        }
        wait(SOON, cx);
        stands_still(cx);
    }
    // One that is over at once never shows a mark.
    let ids = begin(&session, cx);
    for id in &ids {
        hear(&session, inbox(id, None), cx);
    }
    stands_still(cx);

    begin(&session, cx);
    wait(SOON, cx);
    cx.update(|window, _| window.remove_window());
    wait(SILENCE, cx);
    session.read_with(cx, |session, _| assert!(session.check.is_silent()));
}

#[gpui::test]
fn the_panel_keeps_a_row_that_ended_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    let ids = begin(&session, cx);
    wait(SILENCE + SOON, cx);
    let words = cx.debug_bounds("status").expect("the words");
    cx.simulate_click(words.center(), Modifiers::default());
    wait(SOON, cx);
    let panel = session.read_with(cx, |session, _| session.held_focus.clone());
    let rows = (0..=ids.len()).map(|row| format!("doing {row}"));
    let places = Places::of(cx, rows.collect::<Vec<_>>());
    assert!(panel.is_some());

    for id in &ids {
        hear(&session, inbox(id, None), cx);
    }
    places.stand_after("the end of all of it", cx);
    stands_still(cx);

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("doing-panel").is_none());
    assert!(session.read_with(cx, |session, _| session.held_focus.is_none()));
    // The words that were clicked have it, and would open it again.
    let focused = cx.update(|window, cx| window.focused(cx));
    assert!(focused.is_some() && focused != panel);
}

fn open_panel(cx: &mut VisualTestContext) {
    let words = cx.debug_bounds("status").expect("the words");
    cx.simulate_click(words.center(), Modifiers::default());
    wait(SOON, cx);
    assert!(cx.debug_bounds("doing-panel").is_some());
}

/// The session outlives the window, and the next one has to get the keyboard.
#[gpui::test]
fn a_window_closed_over_the_panel_holds_no_keys(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    open_panel(cx);
    cx.update(|window, _| window.remove_window());
    wait(SOON, cx);
    session.read_with(cx, |session, _| assert!(session.held_focus.is_none()));
}

/// Twelve mailboxes do not fit, and they begin one after another.
#[gpui::test]
fn rows_of_a_full_panel_stand_still_when_more_begins(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    let ids = session.update(cx, |session, _| {
        let mailboxes = &mut session.health.mailboxes;
        mailboxes.retain(|_, mailbox| mailbox.is_read());
        for mailbox in mailboxes.values_mut() {
            mailbox.progress = None;
        }
        mailboxes.keys().cloned().collect::<Vec<_>>()
    });
    assert!(ids.len() > 3);
    cx.simulate_resize(size(px(1000.), px(420.)));
    let read = |id: &AccountId, cx: &mut VisualTestContext| {
        let progress = Progress {
            read: 10,
            total: 900,
            is_over: false,
        };
        let account = id.clone();
        hear(&session, SyncEvent::Progress { account, progress }, cx);
        wait(SOON, cx);
    };
    read(&ids[0], cx);
    read(&ids[1], cx);
    open_panel(cx);
    let mut before = cx.debug_bounds("doing 1").expect("the last row");
    for (new, id) in ids[2..].iter().enumerate() {
        read(id, cx);
        let name: &'static str = format!("doing {}", new + 2).leak();
        let after = cx.debug_bounds(name).expect("the same row");
        assert_eq!(after, before, "after {id}");
        before = after;
    }
}
