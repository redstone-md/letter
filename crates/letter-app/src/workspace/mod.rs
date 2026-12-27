//! The main window: account rail, folders, lists and the open conversation.

mod rail;
mod sidebar;
mod view;

pub use view::{
    Archive, Compose, Delete, Dismiss, FocusNext, FocusPrevious, KEY_CONTEXT, Next, Previous,
    Search, ShowMail, ShowMessenger, ShowSettings, Synchronize, Workspace,
};
