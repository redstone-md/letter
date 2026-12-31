//! What Letter says about itself, and where.

use super::*;

fn press(name: &'static str, cx: &mut VisualTestContext) {
    let button = cx.debug_bounds(name).expect("a button");
    cx.simulate_click(button.center(), gpui::Modifiers::default());
    cx.run_until_parked();
}

/// Whoever made a part of the program has to be named in it.
#[gpui::test]
fn the_notices_are_shown_in_the_settings(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    session.update(cx, |session, cx| session.go_to(Page::Settings, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("licence-text").is_none());
    press("about.title", cx);
    press("licences", cx);
    assert!(cx.debug_bounds("licence-text").is_some());
}

#[gpui::test]
fn whoever_asks_why_can_read_how_letter_decides(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    session.update(cx, |session, cx| session.go_to(Page::Unclear, cx));
    settle(&session, cx);
    session.update(cx, Session::explain_current);
    settle(&session, cx);
    assert!(cx.debug_bounds("how-letter-decides").is_none());
    press("rules", cx);
    assert!(cx.debug_bounds("how-letter-decides").is_some());
}

/// One long page hid nearly all of it.
#[gpui::test]
fn the_settings_show_one_category_at_a_time(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    cx.simulate_resize(gpui::size(gpui::px(1000.), gpui::px(760.)));
    session.update(cx, |session, cx| session.go_to(Page::Settings, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("how-letter-decides").is_none());
    press("settings.sorting", cx);
    assert!(cx.debug_bounds("how-letter-decides").is_some());
    press("about.title", cx);
    assert!(cx.debug_bounds("how-letter-decides").is_none());
    assert!(cx.debug_bounds("licences").is_some());
    press("view.accounts", cx);
    session.read_with(cx, |session, _| assert_eq!(session.page, Page::Accounts));
}
