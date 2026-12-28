use gpui::{App, ClickEvent, Context, Div, Entity, Window, div, prelude::*};
use letter_attention::ReturnItem;
use letter_mail::{FolderRole, MessageSummary};
use rust_i18n::t;

use crate::{
    app::triage::Command,
    session::{Session, attention_state::Asking},
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, dp},
    },
};

/// Buttons under the pointer. Deleting is not among them: the reader and the
/// key do it, where nobody hits it by accident.
pub(super) fn quick_actions(session: &Entity<Session>, message: &MessageSummary, cx: &App) -> Div {
    let state = session.read(cx);
    let case = state.attention.case_of(&message.key);
    let case = case.map(|case| ReturnItem::Case(case.id));
    let item = case
        .clone()
        .unwrap_or_else(|| ReturnItem::Mail(message.key.clone()));
    let settle = match case {
        Some(case) => IconButton::new("done", IconName::Check, t!("act.done"))
            .key("D")
            .on_click(act(session, move |session, cx| {
                session.decide(case.clone(), Command::Done, cx);
            })),
        None => {
            let id = message.id;
            IconButton::new("archive", IconName::Archive, t!("action.archive"))
                .key("E")
                .on_click(act(session, move |session, cx| {
                    session.move_by_id(id, FolderRole::Archive, cx);
                }))
        }
    };
    let ask = |question: fn(ReturnItem) -> Asking| {
        let item = item.clone();
        act(session, move |session, cx| {
            session.ask(question(item.clone()), cx);
        })
    };
    div()
        .flex()
        .gap(dp(4.))
        .text_color(Palette::of(cx).text)
        .child(settle.outlined())
        .child(
            IconButton::new("later", IconName::Clock, t!("act.later"))
                .outlined()
                .key("L")
                .on_click(ask(Asking::UntilWhen)),
        )
        .child(
            IconButton::new("why", IconName::Info, t!("act.why"))
                .outlined()
                .key("W")
                .on_click(ask(Asking::Why)),
        )
}

fn act(
    session: &Entity<Session>,
    change: impl Fn(&mut Session, &mut Context<Session>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let session = session.clone();
    move |_, _, cx| {
        // The row below would open the message.
        cx.stop_propagation();
        session.update(cx, |session, cx| change(session, cx));
    }
}
