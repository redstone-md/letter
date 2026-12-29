use std::{sync::Arc, thread::sleep};

use gpui::{EmptyView, TestAppContext, prelude::*};
use letter_settings::Settings;

use super::*;
use crate::app::services::Services;

/// Enter must not open what somebody threw out.
#[gpui::test]
fn spam_stands_last_and_is_never_chosen_by_itself(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let settings = Settings::default();
    let services = Services::demo(&settings).expect("sample mail");
    let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
    let (_, cx) = cx.add_window_view(|_, _| EmptyView);
    let field =
        cx.update(|window, cx| cx.new(|cx| CommandField::new(session, "prize", &[], window, cx)));
    for _ in 0..50 {
        cx.executor().advance_clock(PAUSE);
        cx.run_until_parked();
        if field.read_with(cx, |field, _| field.found.is_some()) {
            break;
        }
        sleep(PAUSE);
    }
    field.read_with(cx, |field, _| {
        let is_spam = |item: &Item| matches!(item.target, Target::Mail(_)) && item.is_out;
        assert!(field.items().any(|(_, item)| is_spam(item)), "it is found");
        assert!(field.current().is_none_or(|(_, item)| !item.is_out));
        let outs: Vec<_> = field.items().map(|(_, item)| item.is_out).collect();
        assert!(outs.is_sorted(), "what was thrown out stands last");
    });
}
