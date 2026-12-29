//! A letter that did not go out, and what the user can do with it.

use gpui::{App, Entity, div, prelude::*};
use rust_i18n::t;

use crate::{
    session::{
        Session,
        writing::{Stuck, WayOut},
    },
    shared::ui::{Button, FaultLine, dp},
};

/// `index` tells its buttons from those of the other lines.
pub fn stopped_line(session: &Entity<Session>, letter: Stuck, index: usize) -> FaultLine {
    let id = letter.id;
    let as_main = matches!(letter.way_out, WayOut::SendAsMain(_));
    let release = match letter.way_out {
        WayOut::Send => Some(t!("action.send")),
        WayOut::SendAgain => Some(t!("outbox.send_again")),
        WayOut::TryAgain => Some(t!("outbox.try_again")),
        WayOut::SendAsMain(address) => Some(t!("outbox.send_as", address = address)),
        WayOut::Wait => None,
    };
    let on = |act: fn(&mut Session, letter_mail::OutgoingId, &mut gpui::Context<Session>)| {
        let session = session.clone();
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            session.update(cx, |session, cx| act(session, id, cx));
        }
    };
    let send = if as_main {
        Session::send_as_main
    } else {
        Session::release
    };
    let release = release.map(|label| {
        Button::new(("release", index), label.into_owned())
            .small()
            .on_click(on(send))
    });
    let open = Button::new(("recall", index), t!("outbox.open"))
        .small()
        .on_click(on(Session::recall));
    let actions = div().flex().flex_none().gap(dp(6.)).children(release);
    FaultLine::new(letter.words).action(actions.child(open))
}
