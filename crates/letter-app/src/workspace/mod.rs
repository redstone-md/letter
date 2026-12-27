//! The main window: the sidebar, lists, the open conversation and what floats above.

mod folder_tree;
mod nav_row;
mod pages;
mod ribbon;
mod sidebar;
mod toast;
mod view;

pub use view::{
    Archive, Compose, Delete, Dismiss, FocusNext, FocusPrevious, KEY_CONTEXT, Next, OpenCurrent,
    Previous, Search, ShowMail, ShowMessenger, ShowSettings, Synchronize, ToggleSidebar, Workspace,
};
