//! What stands on the screen while a server or the store takes its time.

use chrono::{TimeDelta, Utc};
use letter_mail::{Address, Draft, Message, MessageId};

use super::*;
use crate::{
    session::{
        Part,
        writing::{Letter, Sending, Slot, is_leaving},
    },
    shared::patience::{PATIENCE, SILENCE},
};

const AT_LAST: Duration = Duration::from_millis(1);
/// Longer than any sign has to stay.
const AFTERWARDS: Duration = Duration::from_secs(1);

fn has(name: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(name).is_some()
}

fn hold(
    session: &Entity<Session>,
    what: (MessageId, Part),
    is_held: bool,
    cx: &mut VisualTestContext,
) {
    session.update(cx, |session, cx| session.hold_file(what, is_held, cx));
}

/// Opens the first mail with a file, and tells another one.
fn open_with_file(session: &Entity<Session>, cx: &mut VisualTestContext) -> (Message, MessageId) {
    settle_board(session, cx);
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    settle(session, cx);
    let found = session.update(cx, |session, cx| {
        let rows = &session.mail.rows;
        let ids: Vec<_> = (0..rows.len()).filter_map(|at| rows.id_at(at)).collect();
        let mut mails = ids
            .iter()
            .filter_map(|id| session.services.store.message(*id).ok());
        let mail = mails.find(|mail| !mail.attachments.is_empty());
        let mail = mail.expect("a mail with a file");
        let other = ids.into_iter().find(|id| *id != mail.id).expect("another");
        session.open_message(mail.id, cx);
        (mail, other)
    });
    settle(session, cx);
    found
}

#[gpui::test]
fn a_chosen_chat_is_marked_at_once_and_shows_its_head_when_it_takes_long(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    session.update(cx, |session, cx| {
        session.set_mode(MailMode::Messenger, cx);
        session.show(Page::Mail, cx);
    });
    settle(&session, cx);
    let chats = session.read_with(cx, |session, _| session.mail.chats.clone());
    let (first, second) = (chats[0].clone(), chats[1].clone());
    session.update(cx, |session, cx| session.open_chat(first, cx));
    settle(&session, cx);

    session.update(cx, |session, cx| {
        session.hold_chat(second.clone(), cx);
        assert_eq!(session.chosen_chat().map(|it| &it.key), Some(&second.key));
    });
    cx.executor().advance_clock(PATIENCE - AT_LAST);
    assert!(!has("chat-opening", cx));
    cx.executor().advance_clock(AT_LAST);
    assert!(has("chat-opening", cx) && has("working", cx));

    session.update(cx, |session, cx| session.open_chat(second, cx));
    settle(&session, cx);
    assert!(!has("chat-opening", cx) && !has("working", cx));
}

#[gpui::test]
fn a_file_is_marked_until_its_answer_and_only_on_its_own_mail(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let (mail, other) = open_with_file(&session, cx);
    let file = (mail.id, Part::File(0));
    hold(&session, file, true, cx);
    cx.executor().advance_clock(PATIENCE - AT_LAST);
    assert!(!has("working", cx));
    cx.executor().advance_clock(AT_LAST);
    assert!(has("working", cx));

    hold(&session, file, false, cx);
    cx.executor().advance_clock(AFTERWARDS);
    assert!(!has("working", cx));

    hold(&session, file, true, cx);
    cx.executor().advance_clock(PATIENCE);
    assert!(has("working", cx));
    session.update(cx, |session, cx| session.open_message(other, cx));
    settle(&session, cx);
    cx.executor().advance_clock(AFTERWARDS);
    assert!(!has("working", cx));
}

#[gpui::test]
fn a_file_that_does_not_come_is_waited_for_no_longer(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let (mail, _) = open_with_file(&session, cx);
    let gone = Message {
        id: MessageId(-1),
        ..mail
    };
    let file = (gone.id, Part::File(0));
    let is_awaited = |session: &Session| session.mail.downloading.has(file.0, file.1);
    session.update(cx, |session, cx| {
        session.open_attachment(&gone, 0, cx);
        assert!(is_awaited(session));
    });
    wait_for(&session, cx, |session| !is_awaited(session));
    session.read_with(cx, |session, _| {
        assert!(!is_awaited(session) && session.notice.is_some());
    });
}

#[gpui::test]
fn a_download_says_how_much_came_and_falls_silent_only_without_bytes(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let (mail, _) = open_with_file(&session, cx);
    let file = (mail.id, Part::File(0));
    let fetched = |cx: &mut VisualTestContext| {
        let fetched = session.read_with(cx, |session, _| session.mail.downloading.of(mail.id));
        fetched.expect("it is fetched")
    };
    hold(&session, file, true, cx);
    for kilobytes in 1..=4 {
        session.update(cx, |session, _| session.receive(file, 1024));
        cx.executor().advance_clock(SILENCE - AFTERWARDS);
        assert!(fetched(cx).words().contains(&format!(" {kilobytes}")));
        assert!(!fetched(cx).is_silent && has("working", cx));
    }
    cx.executor().advance_clock(2 * AFTERWARDS);
    assert!(
        fetched(cx).is_silent && !has("working", cx),
        "nothing turns"
    );

    session.update(cx, |session, _| session.receive(file, 1));
    cx.executor().advance_clock(AFTERWARDS);
    assert!(!fetched(cx).is_silent && has("working", cx));

    // Two files of one mail fetch it twice, and it is no larger for that.
    let other = (mail.id, Part::File(1));
    hold(&session, other, true, cx);
    session.update(cx, |session, _| session.receive(other, 2048));
    cx.executor().advance_clock(AFTERWARDS);
    assert!(fetched(cx).words().contains(" 4"));
    hold(&session, other, false, cx);
    hold(&session, file, false, cx);
}

#[gpui::test]
fn what_goes_on_elsewhere_stands_where_the_notices_are_and_lets_them_first(
    cx: &mut TestAppContext,
) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    let original = (MessageId(1), Part::Original);
    hold(&session, original, true, cx);
    cx.executor().advance_clock(PATIENCE);
    assert!(has("working", cx));
    session.update(cx, |session, cx| session.inform("Saved", cx));
    cx.run_until_parked();
    assert!(!has("working", cx));
    session.update(cx, Session::dismiss_notice);
    cx.executor().advance_clock(PATIENCE);
    assert!(has("working", cx));
    hold(&session, original, false, cx);
    assert!(!has("working", cx));
}

#[gpui::test]
fn a_letter_is_on_its_way_between_the_way_back_and_the_line_that_it_waits(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    session.update(cx, |session, cx| {
        let letter = Letter {
            account: session.accounts[0].id.clone(),
            answers: None,
            draft: Draft {
                to: Address::parse_list("ann@example.org"),
                subject: "Offer".into(),
                body: "Four hundred.".into(),
                ..Draft::default()
            },
            files: Vec::new(),
            follow_up: None,
            plan: None,
        };
        session.post(letter, Slot::default(), Sending::NewMail, cx, |_, _| {});
    });
    settle(&session, cx);
    let unsent = session.read_with(cx, |session, _| session.services.dispatch.unsent());
    let letter = unsent.expect("the outbox").remove(0);
    let since = letter.content.send_after;
    assert!(since > Utc::now(), "it can be taken back");
    for (seconds, is_shown) in [(-1, false), (0, true), (59, true), (60, false)] {
        let now = since + TimeDelta::seconds(seconds);
        assert_eq!(is_leaving(&letter, now), is_shown, "{seconds}");
    }
}

#[gpui::test]
fn the_draft_that_was_chosen_last_is_the_one_that_is_waited_for(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let (first, second) = (MessageId(-1), MessageId(-2));
    session.update(cx, |session, cx| {
        let account = session.accounts[0].id.clone();
        session.adopt_draft(&account, first, cx);
        session.adopt_draft(&account, second, cx);
        assert_eq!(session.writing.adopting, Some(second));
    });
    wait_for(&session, cx, |session| session.writing.adopting.is_none());

    // A letter that was begun meanwhile keeps the composer.
    session.update(cx, |session, cx| {
        let account = session.accounts[0].id.clone();
        session.adopt_draft(&account, first, cx);
        session.compose(cx);
        assert_eq!(session.writing.adopting, None);
    });
}
