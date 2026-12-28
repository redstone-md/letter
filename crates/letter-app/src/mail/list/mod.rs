//! The list of mail: its rows, what narrows it, and what happens to many
//! messages at once.

mod bulk;
mod bulk_bar;
mod chips;
mod drawing;
mod ends;
mod head;
mod keys;
mod lines;
mod marks;
mod move_sheet;
mod nothing;
mod pane;
mod quick_actions;
mod row;
mod row_parts;
mod scale;
mod scope_name;
mod selection;
pub mod slots;
mod state;
mod targets;

pub use pane::ListPane;
pub use state::ListState;

use gpui::{AnyView, App, Context, Div, Entity, FocusHandle, Window, prelude::*};

use self::move_sheet::MoveSheet;
use crate::{
    areas::Area,
    command::{Command, commands, on_list, on_mail},
    session::Session,
    workspace::Workspace,
};

pub struct ListArea;

impl Area for ListArea {
    fn bind_keys(&self, cx: &mut App) {
        keys::bind(cx);
        move_sheet::bind(cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        keys::listen(root, cx)
    }

    fn commands(&self) -> &'static [Command] {
        static OF_LIST: [Command; 10] = commands! {
            Decide: "command.do.seen", "seen", MailOpen, keys::ToggleSeen, on_mail;
            Decide: "command.do.move", "move", FolderInput, keys::ChooseFolder, on_mail;
            Lists: "command.do.tick", "tick", Check, keys::ToggleSelected, on_list;
            Lists: "command.do.tick_all", "tick", Check, keys::SelectAll, on_list;
            Lists: "command.do.tick_next", "tick", ChevronDown, keys::SelectNext, on_list;
            Lists: "command.do.tick_previous", "tick", ChevronUp, keys::SelectPrevious, on_list;
            Lists: "command.do.first", "top", Rows, keys::GoToStart, on_list;
            Lists: "command.do.last", "last", Rows, keys::GoToEnd, on_list;
            Lists: "command.do.screen_down", "screen", ChevronDown, keys::PageDown, on_list;
            Lists: "command.do.screen_up", "screen", ChevronUp, keys::PageUp, on_list;
        };
        &OF_LIST
    }

    fn overlay(
        &self,
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let sheet = cx.new(|cx| MoveSheet::new(session.clone(), home.clone(), window, cx));
        Some(sheet.into())
    }
}
