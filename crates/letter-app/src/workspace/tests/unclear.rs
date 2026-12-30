//! Unclear by keys: a decision about a whole line, and its undo.

use letter_attention::ReturnItem;

use super::*;

/// Seen in use: the answer to the user's own decision was replaced by "the last
/// mail was settled somewhere else".
#[gpui::test]
fn a_line_that_was_decided_here_did_not_leave_by_itself(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    session.update(cx, |session, cx| session.go_to(Page::Unclear, cx));
    settle_board(&session, cx);
    let (item, who) = session.update(cx, |session, cx| {
        let entries = &session.attention.board.unclear.entries;
        let row = &entries.first().expect("something is unclear").rows[0];
        let (item, who) = (ReturnItem::Mail(row.key.clone()), row.who.clone());
        session.focus_item(item.clone(), cx);
        (item, who)
    });
    sleep(BURST + BURST / 4);
    cx.simulate_keystrokes("s");
    wait_for(&session, cx, |session| {
        session.notice.is_some() && session.attention.cursor.as_ref() != Some(&item)
    });
    session.read_with(cx, |session, _| {
        let notice = session.notice.as_ref().expect("an answer");
        assert!(notice.can_undo, "{}", notice.text);
        assert_ne!(session.attention.cursor.as_ref(), Some(&item));
    });

    sleep(BURST + BURST / 4);
    cx.simulate_keystrokes("secondary-z");
    wait_for(&session, cx, |session| {
        session.attention.cursor.as_ref() == Some(&item)
    });
    session.read_with(cx, |session, _| {
        assert_eq!(session.attention.cursor.as_ref(), Some(&item));
        let notice = session.notice.as_ref().expect("an answer");
        assert!(notice.text.contains(&who), "{}", notice.text);
    });
}
