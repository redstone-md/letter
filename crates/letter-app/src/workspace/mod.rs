//! The main window: the sidebar, lists, the open conversation and what floats above.

mod actions;
mod folder_tree;
mod go_panel;
mod key_guard;
mod nav_row;
mod pages;
mod presence;
mod safety_line;
mod sidebar;
mod status_line;
mod stray_keys;
#[cfg(test)]
pub(crate) mod tests;
mod title_bar;
mod toast;
mod view;
mod window_frame;

pub use actions::{
    Archive, CancelGo, Compose, Delete, Dismiss, Done, FocusNext, FocusPrevious, GoToTop,
    JudgeSpam, Later, NeedsMe, Next, NoAction, OpenCurrent, OpenFound, OpenPanel, PageDown, PageUp,
    Previous, Reply, Search, ShowAccounts, ShowDrafts, ShowLater, ShowMail, ShowMessenger, ShowNow,
    ShowSettings, ShowUnclear, StayVisible, Synchronize, ToggleSidebar, ToggleStar, Undo, Why,
};
pub use sidebar::sidebar_width;
pub use view::{KEY_CONTEXT, Workspace};
