//! What helps while a sign-in waits for the browser.

use gpui::{App, Entity};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::ui::{Button, IconName},
};

/// For a page that did not come up, or was closed. Nothing once the user has
/// signed in there.
pub fn waiting_buttons(session: &Entity<Session>, cx: &App) -> Vec<Button> {
    if session.read(cx).is_back_from_browser() {
        return Vec::new();
    }
    let (again, copied) = (session.clone(), session.clone());
    vec![
        Button::new("open-again", t!("sign_in.open_again"))
            .icon(IconName::ExternalLink)
            .on_click(move |_, _, cx| again.update(cx, Session::reopen_sign_in)),
        Button::new("copy-link", t!("sign_in.copy_link"))
            .on_click(move |_, _, cx| copied.update(cx, Session::copy_sign_in_link)),
    ]
}
