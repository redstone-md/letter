use gpui::TestAppContext;

use super::{open, settle};
use crate::{
    session::Page,
    workspace::tests::steady::{Places, case_names},
};

#[gpui::test]
fn an_offer_waits_until_a_page_is_opened(cx: &mut TestAppContext) {
    let mut desk = open(cx);
    settle(&desk.session, desk.cx);
    let names = case_names(&desk.session, desk.cx);
    let places = Places::of(desk.cx, names);
    desk.find_the_offer();
    places.stand_after("an offer", desk.cx);
    assert!(desk.cx.debug_bounds("update-line").is_none());

    desk.act(|session, cx| session.go_to(Page::Mail, cx));
    desk.cx.run_until_parked();
    assert!(desk.cx.debug_bounds("update-line").is_some());
}
