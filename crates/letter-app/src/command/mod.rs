//! The command field, which finds mail, people, places and commands, and the
//! keys that work at the moment.

mod asking;
mod chip_view;
mod chips;
mod choosing;
mod commands;
mod fact;
mod field;
mod field_view;
mod finder;
mod help;
mod item;
mod key_names;
mod layer;
mod list_head;
mod notes_view;
mod reach;
mod row_view;
mod rows;
mod state;

use gpui::{
    AnyView, App, Context, Div, Entity, FocusHandle, KeyBinding, Window, actions, prelude::*,
};

#[cfg(test)]
pub use asking::server_words;
pub use chips::parse;
pub use commands::{Command, Group, always};
pub(crate) use commands::{commands, on_list, on_mail, on_open_mail};
pub use list_head::search_line;

use self::{layer::Layer, state::Ask};
use crate::{
    areas::{Area, bind_letters},
    session::Session,
    shared::keys::main_key,
    workspace::{KEY_CONTEXT, Workspace},
};

actions!(
    command,
    [
        OpenCommand,
        ShowKeys,
        Quit,
        CopyFact,
        Close,
        NextLine,
        PreviousLine,
        RunLine,
        SaveLine,
    ]
);

pub struct CommandArea;

impl Area for CommandArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("c", Box::new(CopyFact))], cx);
        let (window, field) = (Some(KEY_CONTEXT), Some("CommandField > TextField"));
        cx.bind_keys([
            KeyBinding::new(main_key!("k"), OpenCommand, window),
            KeyBinding::new("f1", ShowKeys, window),
            KeyBinding::new(main_key!("q"), Quit, window),
            KeyBinding::new("escape", Close, Some("CommandField")),
            KeyBinding::new("escape", Close, Some("Keys")),
            KeyBinding::new("down", NextLine, field),
            KeyBinding::new("up", PreviousLine, field),
            KeyBinding::new("enter", RunLine, field),
            KeyBinding::new(main_key!("s"), SaveLine, field),
        ]);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        let root = Workspace::on::<OpenCommand>(root, |it, cx| it.open_command("", cx), cx);
        let root = Workspace::on::<ShowKeys>(root, |it, cx| it.ask_for(Ask::Keys, cx), cx);
        let root = Workspace::on::<Quit>(root, Session::quit, cx);
        Workspace::on::<CopyFact>(root, Session::copy_fact, cx)
    }

    fn overlay(
        &self,
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let (session, home) = (session.clone(), home.clone());
        Some(cx.new(|cx| Layer::new(session, home, window, cx)).into())
    }
}
