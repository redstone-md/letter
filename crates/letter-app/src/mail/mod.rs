//! The classic three-pane view and the composer.

mod composer;
mod list_pane;
mod message_row;
mod module_panel;
mod reader;
mod toolbar;

pub use composer::Composer;
pub use list_pane::ListPane;
pub use module_panel::{module_actions, module_panel};
pub use reader::{Reader, attachment_chips};
