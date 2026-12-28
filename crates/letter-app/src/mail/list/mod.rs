//! The list of mail and its rows.

mod entries;
mod head;
mod lines;
mod pane;
mod quick_actions;
mod row;
pub mod slots;

pub use pane::ListPane;

use crate::areas::Area;

pub struct ListArea;

impl Area for ListArea {}
