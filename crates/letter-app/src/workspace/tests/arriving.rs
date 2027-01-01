//! What stands on the screen and what the keys do while a mail is read from
//! the store.

use gpui::Keystroke;
use letter_attention::ReturnItem;
use letter_mail::MessageId;

use super::*;
use crate::app::presence::Target;

/// The mails of the list, as if nobody had read them.
fn unread(session: &Entity<Session>, cx: &mut VisualTestContext) -> Vec<MessageId> {
    settle_board(session, cx);
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    settle(session, cx);
    let ids: Vec<_> = session.update(cx, |session, cx| {
        let rows = &session.mail.rows;
        let ids: Vec<_> = (0..rows.len()).filter_map(|at| rows.id_at(at)).collect();
        for id in &ids[..4] {
            if is_seen(session, *id) {
                session.toggle_seen_of(*id, cx);
            }
        }
        ids
    });
    settle(session, cx);
    ids
}

fn is_seen(session: &Session, id: MessageId) -> bool {
    let row = session.mail.rows.message(id);
    row.is_some_and(|row| row.state.seen)
}

/// Like a hand that is quicker than the disk: nothing is read between keys.
fn press_at_once(keys: &[&'static str], cx: &mut VisualTestContext) {
    for key in keys {
        let mut key = Keystroke::parse(key).expect("a key");
        if key.key_char.is_none() && key.key.chars().count() == 1 {
            key.key_char = Some(key.key.clone());
        }
        cx.update(|window, cx| window.dispatch_keystroke(key, cx));
    }
}

fn answer_of(cx: &mut VisualTestContext) -> (bool, String) {
    cx.update(|window, cx| {
        let workspace = window.root::<Workspace>().flatten().expect("the window");
        let reader = workspace.read(cx).reader.read(cx);
        reader.answer_field(window, cx)
    })
}

#[gpui::test]
fn its_head_stands_at_once_and_it_is_read_when_it_is_there(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let id = unread(&session, cx)[1];
    session.update(cx, |session, cx| session.open_message(id, cx));
    session.read_with(cx, |session, _| {
        assert_eq!(session.current_message(), Some(id));
        assert!(session.mail.arriving.is_some());
        assert!(session.mail.thread.is_empty());
        assert!(!is_seen(session, id));
    });
    assert!(cx.debug_bounds("arriving").is_some());
    let places = ["subject", "head"].map(|name| (name, cx.debug_bounds(name)));

    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.mail.arriving.is_none());
        assert!(session.mail.thread.iter().any(|mail| mail.id == id));
        assert!(is_seen(session, id));
    });
    for (name, place) in places {
        let (before, now) = (place.expect(name), cx.debug_bounds(name).expect(name));
        assert_eq!(before.origin, now.origin, "{name}");
        assert_eq!(before.size.height, now.size.height, "{name}");
    }
}

#[gpui::test]
fn only_the_last_of_two_quick_steps_arrives(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    session.update(cx, |session, cx| session.open_message(ids[0], cx));
    session.update(cx, |session, cx| session.step(true, cx));
    session.update(cx, |session, cx| session.step(true, cx));
    cx.executor()
        .advance_clock(crate::session::seeing::LOOKED_AT);
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.mail.thread.iter().any(|mail| mail.id == ids[2]));
        assert!(!is_seen(session, ids[0]) && !is_seen(session, ids[1]));
        assert!(is_seen(session, ids[2]));
    });
}

#[gpui::test]
fn a_key_acts_on_the_mail_that_is_on_its_way(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    session.update(cx, |session, cx| session.open_message(ids[0], cx));
    settle(&session, cx);
    session.update(cx, |session, cx| session.step(true, cx));
    sleep(BURST + BURST / 4);
    press_at_once(&["e"], cx);
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.position(ids[0]).is_some());
        assert!(session.position(ids[1]).is_none());
    });
}

#[gpui::test]
fn a_mail_that_is_closed_or_cannot_be_read_never_opens(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let id = unread(&session, cx)[1];
    session.update(cx, |session, cx| session.open_message(id, cx));
    session.update(cx, |session, cx| session.close_reader(cx));
    settle(&session, cx);
    let is_closed = |session: &Session| {
        let mail = &session.mail;
        !mail.is_reading && mail.selected.is_none() && mail.thread.is_empty()
    };
    session.read_with(cx, |session, _| {
        assert!(is_closed(session) && !is_seen(session, id));
        assert!(session.notice.is_none());
    });

    session.update(cx, |session, cx| session.open_message(MessageId(-1), cx));
    session.read_with(cx, |session, _| assert!(session.mail.is_reading));
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(is_closed(session) && session.mail.arriving.is_none());
        assert!(session.notice.is_some());
    });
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

/// The store may be busy for a second when somebody clicks a notification.
#[gpui::test]
fn a_notification_opens_its_page_at_once_and_then_its_mail(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    let case = session.update(cx, |session, cx| {
        session.go_to(Page::Mail, cx);
        session.attention.board.needs_me[0].id
    });
    let click = |cx: &mut VisualTestContext| {
        session.update(cx, |session, cx| {
            session.open_target(&Target::Case(case), cx)
        });
    };
    click(cx);
    session.read_with(cx, |session, _| {
        assert_eq!(session.page, Page::Now);
        assert!(!session.mail.is_reading);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.mail.is_reading && !session.mail.thread.is_empty());
        assert_eq!(session.attention.cursor, Some(ReturnItem::Case(case)));
    });

    click(cx);
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(!session.mail.is_reading, "the user has gone on");
    });
}

/// With the window closed the click opens it, which is a visit to its page.
#[gpui::test]
fn a_notification_opens_its_mail_in_a_window_that_was_closed(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    session.update(cx, |session, cx| {
        let case = session.attention.board.needs_me[0].id;
        session.lose_window();
        session.open_target(&Target::Case(case), cx);
        session.find_window(cx);
        session.look_anew(cx);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| assert!(session.mail.is_reading));
}

/// A wait that was broken off must not count for the next mail.
#[gpui::test]
fn each_wait_begins_without_a_sign(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let ids = unread(&session, cx);
    session.update(cx, |session, cx| session.open_message(ids[0], cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    session.update(cx, |session, cx| session.close_reader(cx));
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    session.update(cx, |session, cx| session.open_message(ids[1], cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("arriving").is_some());
    assert!(cx.debug_bounds("working").is_none());
}
