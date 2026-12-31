//! What helps while a sign-in waits for the browser.

use gpui::Entity;
use rust_i18n::t;

use crate::{
    session::Session,
    shared::ui::{Button, IconName},
};

/// For a page that did not come up, or was closed.
pub fn waiting_buttons(session: &Entity<Session>) -> [Button; 2] {
    let (again, copied) = (session.clone(), session.clone());
    [
        Button::new("open-again", t!("sign_in.open_again"))
            .icon(IconName::ExternalLink)
            .on_click(move |_, _, cx| again.update(cx, Session::reopen_sign_in)),
        Button::new("copy-link", t!("sign_in.copy_link"))
            .on_click(move |_, _, cx| copied.update(cx, Session::copy_sign_in_link)),
    ]
}
