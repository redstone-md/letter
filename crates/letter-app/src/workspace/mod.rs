//! The main window: the sidebar, lists, the open conversation and what floats above.

mod actions;
mod area_views;
mod beginning;
mod doing_panel;
mod doing_row;
mod doing_words;
mod folder_tree;
mod go_panel;
mod key_guard;
mod key_watch;
mod layer;
mod letters;
mod nav_row;
mod outbox_line;
mod pages;
mod presence;
mod pulse;
mod safety_line;
mod sidebar;
mod status_line;
mod stray_keys;
#[cfg(test)]
pub(crate) mod tests;
mod title_bar;
mod toast;
mod unopened;
mod view;
mod waiting_lines;
mod window_frame;

pub use actions::{
    Archive, CancelGo, Compose, Delete, Dismiss, Done, FocusNext, FocusPrevious, GoToTop,
    JudgeSpam, Later, NeedsMe, Next, NoAction, OpenCurrent, OpenPanel, PageDown, PageUp, Previous,
    Reply, Search, ShowAccounts, ShowFirstLook, ShowLater, ShowMail, ShowMessenger, ShowNow,
    ShowSettings, ShowUnclear, StayVisible, Synchronize, ToggleSidebar, ToggleStar, Undo, Why,
};
pub use doing_panel::bind_keys as bind_doing_keys;
pub use key_guard::Words;
pub use sidebar::sidebar_width;
pub use title_bar::TITLE_BAR;
pub use view::{KEY_CONTEXT, Workspace};
pub use window_frame::sheet_corners;
