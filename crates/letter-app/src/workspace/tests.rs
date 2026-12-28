//! The keys of the whole window.

use std::{sync::Arc, thread::sleep};

use gpui::{Entity, TestAppContext, VisualTestContext, prelude::*};
use letter_settings::Settings;

use super::{Workspace, key_guard::BURST};
use crate::{
    app::{keys::bind_keys, services::Services},
    session::{Page, Session},
};

fn open(cx: &mut TestAppContext) -> (Entity<Session>, &mut VisualTestContext) {
    // The network runtime wakes tasks from its own threads.
    cx.executor().allow_parking();
    let settings = Settings::default();
    let services = Services::demo(&settings).expect("sample mail");
    cx.update(bind_keys);
    let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
    let shown = session.clone();
    let (_, window) = cx.add_window_view(|window, cx| Workspace::new(shown, window, cx));
    (session, window)
}

#[gpui::test]
fn every_page_is_left_with_the_same_two_keys(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    let pages = [
        Page::Unclear,
        Page::Later,
        Page::Mail,
        Page::Accounts,
        Page::AddAccount,
        Page::Settings,
    ];
    for page in pages {
        session.update(cx, |session, cx| session.go_to(page, cx));
        cx.run_until_parked();
        // Quicker keys would belong to a password that was typed beside its field.
        sleep(BURST + BURST / 4);
        cx.simulate_keystrokes("g n");
        session.read_with(cx, |session, _| {
            assert_eq!(session.page, Page::Now, "from {page:?}");
        });
    }
}
