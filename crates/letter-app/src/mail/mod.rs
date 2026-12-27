//! The list, the open thread and the composer.

mod attachments;
mod composer;
pub mod designed;
mod letters;
mod list_pane;
mod message_row;
mod message_view;
mod module_panel;
mod reader;
mod toolbar;

pub use attachments::{AttachmentTray, accept_files, attach_button, received_files};
pub use composer::Composer;
pub use list_pane::ListPane;
pub use module_panel::{module_actions, module_panel};
pub use reader::Reader;
