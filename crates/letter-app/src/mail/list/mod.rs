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
mod pane;
mod question;
mod quick_actions;
mod row;
mod row_parts;
mod scale;
mod selection;
pub mod slots;
mod state;
mod targets;

pub use pane::ListPane;
pub use state::ListState;

use gpui::{AnyView, App, Context, Div, Entity, FocusHandle, Window, prelude::*};

use self::move_sheet::MoveSheet;
use crate::{areas::Area, session::Session, workspace::Workspace};

pub struct ListArea;

impl Area for ListArea {
    fn bind_keys(&self, cx: &mut App) {
        keys::bind(cx);
        move_sheet::bind(cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        keys::listen(root, cx)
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
