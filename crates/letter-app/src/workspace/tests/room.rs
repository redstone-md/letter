//! What has to stay in sight in the smallest window.

use gpui::{TestAppContext, px, size};

use super::{open, settle};
use crate::session::Page;

/// Seen in a window of 1000 by 760: "Delete" was cut, and no way was left to
/// close the bar.
#[gpui::test]
fn the_bar_of_ticked_mail_keeps_all_its_buttons(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    cx.simulate_resize(size(px(1000.), px(760.)));
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    cx.run_until_parked();
    // Somebody in the sample wrote more than one mail.
    for index in 0..40 {
        session.update(cx, |session, cx| {
            session.clear_selection(cx);
            if let Some(id) = session.mail.rows.id_at(index) {
                session.toggle_selected(id, cx);
            }
        });
        settle(&session, cx);
        if cx.debug_bounds("alike").is_some() {
            break;
        }
    }
    for text_size in [14., 15., 17.] {
        session.update(cx, |session, cx| {
            session.settings.appearance.font_size = text_size;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let mut end = px(0.);
        for button in [
            "alike",
            "action.archive",
            "act.spam",
            "action.delete",
            "close-bulk",
        ] {
            let place = cx.debug_bounds(button).expect(button);
            assert!(place.left() >= end, "{button} at size {text_size}");
            end = place.right();
        }
        assert!(end <= px(1000.), "size {text_size} ends at {end}");
    }
}
