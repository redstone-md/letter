//! The list, the open thread and the composer.

mod after_sending;
mod answer;
mod attachments;
mod case_card;
pub mod composer;
pub mod designed;
mod dossier;
pub mod groups;
mod letters;
mod link_card;
mod link_row;
mod link_walk;
pub mod list;
mod marked_text;
mod message_menu;
mod message_notes;
mod message_view;
mod module_panel;
mod opening;
mod passage;
mod reader;
mod reader_area;
mod reading_page;
mod recipients;
mod signs;
mod sources;
mod text_links;
mod toolbar;
mod wire;

pub use answer::Answer;
pub use attachments::{AttachmentTray, accept_files, attach_button, received_files};
pub use composer::Composer;
pub use list::{ListPane, ListState};
pub use module_panel::{module_actions, module_panel};
pub use reader::Reader;
pub use reader_area::ReaderArea;
