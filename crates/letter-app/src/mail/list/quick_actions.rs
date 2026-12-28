//! What can be done with the row under the pointer.

use gpui::{App, ClickEvent, Context, Div, Entity, Window, div, prelude::*};
use letter_mail::{FolderRole, MessageSummary};
use rust_i18n::t;

use crate::{
    session::{Session, attention_state::Asking},
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, dp},
    },
};

type Act = fn(&mut Session, &mut Context<Session>);

const ARCHIVE: (IconName, &str, &str, Act) =
    (IconName::Archive, "action.archive", "E", |session, cx| {
        session.move_current(FolderRole::Archive, cx);
    });
const LATER: (IconName, &str, &str, Act) = (IconName::Clock, "act.later", "L", |session, cx| {
    session.ask_about_current(Asking::UntilWhen, cx);
});
const DONE: (IconName, &str, &str, Act) =
    (IconName::Check, "act.done", "D", Session::finish_current);
const WHY: (IconName, &str, &str, Act) =
    (IconName::Question, "act.why", "W", Session::explain_current);
const NOT_SPAM: (IconName, &str, &str, Act) = (
    IconName::NotSpam,
    "act.not_spam",
    "B",
    Session::judge_current,
);
const DELETE: (IconName, &str, &str, Act) = (
    IconName::Trash,
    "action.delete",
    "Del",
    Session::delete_current,
);
const TO_INBOX: (IconName, &str, &str, Act) =
    (IconName::Inbox, "list.many.to_inbox", "", |session, cx| {
        session.move_current(FolderRole::Inbox, cx);
    });

/// Buttons that take the place of the fact under the pointer. Each does what
/// its key does to the row under the cursor.
pub(super) fn quick_actions(session: &Entity<Session>, message: &MessageSummary, cx: &App) -> Div {
    let state = session.read(cx);
    let is_case = state.attention.case_of(&message.key).is_some();
    let acts = match state.listed_role() {
        Some(FolderRole::Trash) => vec![TO_INBOX, DELETE],
        Some(FolderRole::Drafts) => vec![DELETE],
        _ if state.lists_spam() => vec![NOT_SPAM, WHY],
        _ if is_case => vec![ARCHIVE, LATER, DONE],
        _ => vec![ARCHIVE, LATER, WHY],
    };
    let id = message.id;
    let buttons = acts.into_iter().map(|(icon, name, key, act)| {
        let session = session.clone();
        IconButton::new(name, icon, t!(name))
            .outlined()
            .when(!key.is_empty(), |button| button.key(key))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                // The row below would open the message.
                cx.stop_propagation();
                session.update(cx, |session, cx| {
                    session.mail.cursor = Some(id);
                    act(session, cx);
                });
            })
    });
    div()
        .flex()
        .gap(dp(4.))
        .text_color(Palette::of(cx).text)
        .children(buttons)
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
