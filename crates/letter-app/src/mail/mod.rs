//! The list, the open thread and the composer.

mod composer;
pub mod designed;
mod letters;
mod list_pane;
mod message_row;
mod message_view;
mod module_panel;
mod reader;
mod toolbar;

pub use composer::Composer;
pub use list_pane::ListPane;
pub use message_view::attachment_chips;
pub use module_panel::{module_actions, module_panel};
pub use reader::Reader;
