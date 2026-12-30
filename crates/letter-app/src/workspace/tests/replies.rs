//! Saved replies come into the letter with the keys of the window.

use gpui::Modifiers;
use letter_mail::DraftStore as _;
use letter_settings::SavedReply;

use super::*;

fn press(keys: &str, session: &Entity<Session>, cx: &mut VisualTestContext) {
    sleep(BURST + BURST / 4);
    cx.simulate_keystrokes(keys);
    settle(session, cx);
}

fn send(session: &Entity<Session>, cx: &mut VisualTestContext) {
    let main = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_modifiers_change(main);
    press("secondary-enter", session, cx);
    cx.simulate_modifiers_change(Modifiers::none());
}

#[gpui::test]
fn a_reply_waits_until_its_places_are_filled_in(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let book = session.read_with(cx, |session, _| session.services.replies.clone());
    let reply = SavedReply {
        name: "Visit".into(),
        text: "Hello {name}, does {ask: which day?} suit you? {ask: what time?}".into(),
        ..SavedReply::default()
    };
    book.add(reply).expect("a reply");
    session.update(cx, |session, cx| {
        session.go_to(Page::Mail, cx);
        let id = session.mail.rows.id_at(1).expect("a mail");
        session.open_message(id, cx);
    });
    settle(&session, cx);
    press("r", &session, cx);
    press("secondary-k", &session, cx);
    book.remove("Visit").expect("it is there");
    press("enter", &session, cx);
    cx.simulate_input("Tuesday");
    send(&session, cx);
    let unsent = |session: &Session| session.services.dispatch.unsent().expect("the outbox");
    session.read_with(cx, |session, _| {
        assert!(unsent(session).is_empty(), "a place is still open");
    });

    press("tab", &session, cx);
    cx.simulate_input("At ten.");
    send(&session, cx);
    session.read_with(cx, |session, _| {
        assert_eq!(unsent(session).len(), 1);
        let drafts = session.services.work.drafts().expect("the drafts");
        let text = &drafts[0].preview;
        assert!(text.ends_with("does Tuesday suit you? At ten."), "{text}");
        assert!(!text.contains("{name}"), "{text}");
    });
}
