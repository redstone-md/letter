use gpui::{App, ClickEvent, Context, Div, Entity, Window, div, prelude::*};
use letter_mail::{FolderRole, MessageId, MessageSummary};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, dp},
    },
};

/// Buttons that take the place of the fact under the pointer.
pub(super) fn quick_actions(session: &Entity<Session>, message: &MessageSummary, cx: &App) -> Div {
    let id = message.id;
    let act = |change: fn(&mut Session, MessageId, &mut Context<Session>)| {
        let session = session.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            // The row below would open the message.
            cx.stop_propagation();
            session.update(cx, |session, cx| change(session, id, cx));
        }
    };
    div()
        .flex()
        .gap(dp(4.))
        .text_color(Palette::of(cx).text)
        .child(
            IconButton::new("star", IconName::Star, t!("action.star"))
                .outlined()
                .active(message.state.flagged)
                .on_click(act(Session::toggle_flag)),
        )
        .child(
            IconButton::new("archive", IconName::Archive, t!("action.archive"))
                .outlined()
                .key("E")
                .on_click(act(|session, id, cx| {
                    session.move_by_id(id, FolderRole::Archive, cx);
                })),
        )
        .child(
            IconButton::new("delete", IconName::Trash, t!("action.delete"))
                .outlined()
                .key("Del")
                .on_click(act(|session, id, cx| {
                    session.move_by_id(id, FolderRole::Trash, cx);
                })),
        )
}
