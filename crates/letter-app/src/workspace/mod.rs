//! The main window: the sidebar, lists, the open conversation and what floats above.

mod actions;
mod folder_tree;
mod nav_row;
mod pages;
mod safety_line;
mod sidebar;
mod status_line;
mod title_bar;
mod toast;
mod view;
mod window_frame;

pub use actions::{
    Archive, Compose, Delete, Dismiss, FocusNext, FocusPrevious, Next, OpenCurrent, Previous,
    Search, ShowMail, ShowMessenger, ShowNow, ShowSettings, Synchronize, ToggleSidebar, Undo,
};
pub use view::{KEY_CONTEXT, Workspace};
