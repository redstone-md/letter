//! The main window: the sidebar, lists, the open conversation and what floats above.

mod actions;
mod folder_tree;
mod nav_row;
mod pages;
mod ribbon;
mod safety_line;
mod sidebar;
mod status_line;
mod toast;
mod view;

pub use actions::{
    Archive, Compose, Delete, Dismiss, FocusNext, FocusPrevious, Next, OpenCurrent, Previous,
    Search, ShowMail, ShowMessenger, ShowSettings, Synchronize, ToggleSidebar,
};
pub use view::{KEY_CONTEXT, Workspace};
