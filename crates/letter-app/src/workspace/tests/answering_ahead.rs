//! An answer that is asked for before its mail was read.

use letter_mail::MessageId;

use super::{
    arriving::{press_at_once, unread},
    *,
};

fn answer_of(cx: &mut VisualTestContext) -> (bool, String) {
    cx.update(|window, cx| {
        let workspace = window.root::<Workspace>().flatten().expect("the window");
        let reader = workspace.read(cx).reader.read(cx);
        reader.answer_field(window, cx)
    })
}

/// Who answers from the list types on, and no letter may be a command.
#[gpui::test]
fn an_answer_begins_before_its_mail_is_there(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    session.update(cx, |session, cx| {
        session.open_message(ids[1], cx);
        session.close_reader(cx);
    });
    sleep(BURST + BURST / 4);
    press_at_once(&["r"], cx);
    assert!(session.read_with(cx, |session, _| session.mail.arriving.is_some()));
    sleep(BURST + BURST / 4);
    press_at_once(&["e", "x", "backspace", "space", "d"], cx);
    settle(&session, cx);
    assert_eq!(answer_of(cx), (true, "e d".to_owned()));
    session.read_with(cx, |session, _| {
        assert!(session.position(ids[1]).is_some(), "it was archived");
    });
}

/// The thread is here already, so nothing arrives and the field stays.
#[gpui::test]
fn a_text_stays_on_the_way_to_another_mail_of_its_conversation(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    let (first, second) = session.read_with(cx, |session, _| {
        let thread_of = |id: &MessageId| {
            let row = session.mail.rows.message(*id)?;
            Some((row.account.clone(), row.thread_key.clone()))
        };
        let pairs = ids.iter().enumerate().find_map(|(at, id)| {
            let thread = thread_of(id)?;
            let other = ids[at + 1..]
                .iter()
                .find(|it| thread_of(it).as_ref() == Some(&thread));
            Some((*id, *other?))
        });
        pairs.expect("a conversation of two mails")
    });
    session.update(cx, |session, cx| session.open_message(first, cx));
    settle(&session, cx);
    sleep(BURST + BURST / 4);
    press_at_once(&["r"], cx);
    cx.simulate_input("At ten.");
    session.update(cx, |session, cx| session.open_message(second, cx));
    session.read_with(cx, |session, _| {
        assert!(session.mail.arriving.is_none());
        assert_eq!(session.mail.selected, Some(second));
    });
    settle(&session, cx);
    assert_eq!(answer_of(cx).1, "At ten.");
}

/// The keyboard is where the user went meanwhile.
#[gpui::test]
fn an_answer_that_was_asked_for_takes_no_field_its_keys(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    session.update(cx, |session, cx| {
        session.open_message(ids[1], cx);
        session.close_reader(cx);
    });
    sleep(BURST + BURST / 4);
    press_at_once(&["r"], cx);
    session.update(cx, |session, cx| session.open_command("", cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(session.read_with(cx, |session, _| session.mail.arriving.is_some()));
    settle(&session, cx);
    assert!(!answer_of(cx).0);
}

/// The draft is looked for when the mail is there, and only an empty field
/// takes it.
#[gpui::test]
fn what_is_typed_ahead_joins_the_draft_of_the_conversation(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    session.update(cx, |session, cx| session.open_message(ids[1], cx));
    settle(&session, cx);
    sleep(BURST + BURST / 4);
    press_at_once(&["r"], cx);
    cx.simulate_input("At ten");
    cx.executor().advance_clock(Duration::from_secs(5));
    settle(&session, cx);
    session.update(cx, |session, cx| session.open_message(ids[3], cx));
    settle(&session, cx);
    assert_eq!(answer_of(cx).1, "");
    session.update(cx, |session, cx| {
        session.open_message(ids[1], cx);
        session.close_reader(cx);
    });
    sleep(BURST + BURST / 4);
    press_at_once(&["r"], cx);
    sleep(BURST + BURST / 4);
    press_at_once(&["."], cx);
    settle(&session, cx);
    assert_eq!(answer_of(cx), (true, "At ten.".to_owned()));
}
