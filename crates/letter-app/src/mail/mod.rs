//! The list, the open thread and the composer.

mod after_sending;
mod attachments;
mod case_card;
pub mod composer;
pub mod designed;
mod dossier;
mod letters;
mod link_card;
mod link_row;
mod list_entries;
mod list_head;
mod list_lines;
mod list_pane;
mod marked_text;
mod message_notes;
mod message_row;
mod message_view;
mod module_panel;
mod nothing;
mod opening;
mod passage;
mod quick_actions;
mod reader;
mod reading_page;
mod recipients;
mod row_slots;
mod row_style;
mod sources;
mod toolbar;
mod wire;

pub use attachments::{AttachmentTray, accept_files, attach_button, received_files};
pub use composer::Composer;
pub use list_head::SEARCH_CONTEXT;
pub use list_pane::ListPane;
pub use module_panel::{module_actions, module_panel};
pub use reader::Reader;
