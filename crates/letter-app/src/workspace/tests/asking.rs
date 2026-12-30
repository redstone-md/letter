//! A search goes on at the servers only when it is told to.

use super::*;

#[gpui::test]
fn servers_add_what_is_not_found_here_and_say_who_was_silent(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    // Only a server finds the middle of "Invitation".
    let text = "vitat";
    session.update(cx, |session, cx| session.show_results(text, cx));
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert_eq!(session.mail.rows.len(), 0);
        assert!(session.server_hits(text).is_empty());
    });

    session.update(cx, |session, cx| session.ask_servers(text, cx));
    settle(&session, cx);
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(session.mail.rows.len() >= 2);
        let words = crate::command::server_words(session, text).expect("an answer");
        assert!(words.contains("11 of 12 servers answered"), "{words}");
        assert!(words.contains("m.sol@univerzita.example did not answer"));
    });
}
