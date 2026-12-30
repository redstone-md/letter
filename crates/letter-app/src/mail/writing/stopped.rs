//! A letter that did not go out, and what the user can do with it.

use gpui::{AnyElement, App, Entity, div, prelude::*};
use rust_i18n::t;

use crate::{
    session::{
        Session,
        writing::{Stuck, WayOut},
    },
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconName, TypeScale, dp, icon},
    },
};

/// `index` tells its buttons from those of the other lines.
pub fn stopped_line(
    session: &Entity<Session>,
    letter: Stuck,
    index: usize,
    cx: &App,
) -> AnyElement {
    let id = letter.id;
    let is_planned = matches!(letter.way_out, WayOut::Planned);
    let release = match &letter.way_out {
        WayOut::Send | WayOut::Planned => Some(t!("outbox.send_now")),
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
    let send = match letter.way_out {
        WayOut::SendAsMain(_) => Session::send_as_main,
        WayOut::Planned => Session::send_now,
        _ => Session::release,
    };
    let release = release.map(|label| {
        Button::new(("release", index), label.into_owned())
            .small()
            .on_click(on(send))
    });
    let can_wait = matches!(letter.way_out, WayOut::Send | WayOut::Planned);
    let later = can_wait.then(|| {
        Button::new(("other-time", index), t!("outbox.other_time"))
            .small()
            .on_click(on(Session::ask_time_of))
    });
    let open = if letter.has_draft {
        t!("outbox.open")
    } else {
        t!("outbox.do_not_send")
    };
    let open = Button::new(("recall", index), open)
        .small()
        .on_click(on(Session::recall));
    let actions = div().flex().flex_none().gap(dp(6.)).children(release);
    let actions = actions.children(later).child(open);
    if is_planned {
        // It goes out by itself: nothing is wrong.
        return div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(8.))
            .type_body()
            .child(icon(IconName::Clock, dp(16.), Palette::of(cx).muted))
            .child(div().flex_1().min_w(dp(200.)).child(letter.words))
            .child(actions)
            .into_any_element();
    }
    FaultLine::new(letter.words)
        .action(actions)
        .into_any_element()
}
