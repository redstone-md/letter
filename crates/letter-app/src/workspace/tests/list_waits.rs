//! What stands in the list while another one is read.

use gpui::{Context, Modifiers};
use letter_mail::{FolderRole, MailScope, MessageId};

use super::{arriving::press_at_once, *};
use crate::shared::patience::PATIENCE;

const AT_LAST: Duration = Duration::from_millis(1);

fn of_role(role: FolderRole) -> MailScope {
    MailScope::Role {
        account: None,
        role,
    }
}

/// Asks for another list while the store is busy.
fn ask(
    session: &Entity<Session>,
    cx: &mut VisualTestContext,
    ask: impl FnOnce(&mut Session, &mut Context<Session>),
) {
    session.update(cx, |session, cx| {
        ask(session, cx);
        session.hold_lists(cx);
    });
}

fn answer(session: &Entity<Session>, cx: &mut VisualTestContext) {
    session.update(cx, |session, cx| session.reload(cx));
    settle(session, cx);
}

fn has(name: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(name).is_some()
}

fn first_row(session: &Entity<Session>, cx: &mut VisualTestContext) -> &'static str {
    let id = session.read_with(cx, |session, _| session.mail.rows.id_at(0));
    format!("mail {}", id.expect("a mail").0).leak()
}

fn open_list(session: &Entity<Session>, cx: &mut VisualTestContext) {
    settle_board(session, cx);
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    settle(session, cx);
}

#[gpui::test]
fn another_folder_keeps_the_rows_for_a_moment_and_then_their_places(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    open_list(&session, cx);
    let old = first_row(&session, cx);
    ask(&session, cx, |session, cx| {
        session.open_scope(of_role(FolderRole::Sent), cx);
    });
    let head = cx.debug_bounds("list-head");

    cx.executor().advance_clock(PATIENCE - AT_LAST);
    assert!(has(old, cx) && !has("placeholders", cx));
    cx.executor().advance_clock(AT_LAST);
    assert!(!has(old, cx) && has("placeholders", cx) && has("working", cx));
    assert_eq!(cx.debug_bounds("list-head"), head);

    answer(&session, cx);
    let new = first_row(&session, cx);
    assert!(has(new, cx) && !has("placeholders", cx) && !has("working", cx));
    assert_eq!(cx.debug_bounds("list-head"), head);
}

#[gpui::test]
fn an_empty_list_says_nothing_of_the_next_one(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    open_list(&session, cx);
    session.update(cx, |session, cx| session.search("nothing has this", cx));
    settle(&session, cx);
    assert!(has("nothing", cx));

    ask(&session, cx, |session, cx| session.search("ticket", cx));
    assert!(!has("nothing", cx));
    cx.executor().advance_clock(PATIENCE);
    assert!(!has("nothing", cx) && has("placeholders", cx));
    answer(&session, cx);
    let found = first_row(&session, cx);
    assert!(has(found, cx) && !has("placeholders", cx));

    // What was found stays until the next words are answered.
    ask(&session, cx, |session, cx| session.search("tick", cx));
    cx.executor().advance_clock(PATIENCE);
    assert!(has(found, cx) && !has("placeholders", cx) && has("working", cx));
}

#[gpui::test]
fn the_same_list_read_again_keeps_its_rows(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    open_list(&session, cx);
    let row = first_row(&session, cx);
    ask(&session, cx, Session::reload);
    cx.executor().advance_clock(Duration::from_secs(30));
    assert!(has(row, cx) && !has("placeholders", cx) && !has("working", cx));
}

#[gpui::test]
fn a_reading_that_fails_leaves_no_places_behind(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    open_list(&session, cx);
    ask(&session, cx, |session, cx| {
        session.mail.selected = Some(MessageId(-1));
        session.search("ticket", cx);
    });
    cx.executor().advance_clock(PATIENCE);
    assert!(has("placeholders", cx));
    answer(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.notice.is_some() && !session.is_list_coming());
    });
    assert!(!has("placeholders", cx) && !has("working", cx));
}

#[gpui::test]
fn no_key_acts_on_a_row_that_left_the_screen(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    open_list(&session, cx);
    let count = session.update(cx, |session, cx| {
        session.step(true, cx);
        let id = session.current_message().expect("a mail");
        session.toggle_selected(id, cx);
        session.mail.rows.len()
    });
    ask(&session, cx, |session, cx| session.search("ticket", cx));
    cx.executor().advance_clock(PATIENCE);
    sleep(BURST + BURST / 4);
    session.update(cx, |session, cx| {
        assert_eq!(session.current_message(), None);
        assert!(session.selection().is_none());
        session.step(true, cx);
        assert!(!session.mail.is_reading);
    });
    press_at_once(&["e", "delete", "x", "enter"], cx);
    session.read_with(cx, |session, _| {
        assert!(session.mail.moves.is_empty() && !session.mail.is_reading);
        assert_eq!(session.mail.rows.len(), count);
    });
}

#[gpui::test]
fn rows_below_an_open_mail_are_not_built_and_stand_there_when_it_closes(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    open_list(&session, cx);
    let row = first_row(&session, cx);
    let place = cx.debug_bounds(row);
    assert!(place.is_some());
    cx.simulate_click(place.expect("a row").center(), Modifiers::default());
    settle(&session, cx);
    cx.executor().advance_clock(PATIENCE);
    session.read_with(cx, |session, _| assert!(session.is_list_covered()));
    assert!(!has(row, cx));

    // The row that had the focus is gone, and keys act all the same.
    let opened = session.read_with(cx, |session, _| session.mail.selected);
    sleep(BURST + BURST / 4);
    press_at_once(&["j"], cx);
    settle(&session, cx);
    session.read_with(cx, |session, _| assert_ne!(session.mail.selected, opened));
    press_at_once(&["escape"], cx);
    settle(&session, cx);
    session.read_with(cx, |session, _| assert!(!session.is_list_covered()));
    assert_eq!(cx.debug_bounds(row), place);
}
