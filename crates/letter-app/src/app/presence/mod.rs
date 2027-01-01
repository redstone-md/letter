//! Letter without its window: alerts, tray, start with the computer, and one
//! program for each data folder.
//!
//! Everything from outside goes through two queues. `watch` owns the window and
//! the tray and answers `Wish`; `herald` looks at the stores and shows what the
//! planner in `alerts`, `reminders`, `faults` and `digest` decides. Nothing is
//! written as told before the desktop took it, so a crash repeats an alert and
//! never loses one.

mod alerts;
pub mod autostart;
mod buttons;
mod clicks;
mod clock;
mod digest;
mod faults;
mod glance;
#[cfg(any(windows, target_os = "macos"))]
mod gpui_toast;
mod herald;
mod icon;
pub mod instance;
#[cfg(target_os = "linux")]
mod linux_toast;
mod look;
mod marks;
mod moments;
mod newer;
mod plan;
mod reading;
mod reminders;
mod screen;
mod telling;
#[cfg(test)]
mod tests;
mod toast;
#[cfg(any(windows, test))]
mod toast_xml;
mod tray;
mod trouble;
mod unheard;
mod vanishing;
mod visit;
mod watch;
#[cfg(windows)]
mod windows_identity;
#[cfg(windows)]
mod windows_toast;
mod words;

use futures::channel::mpsc;

pub use self::{
    moments::reminders_of,
    plan::Target,
    toast::{ToastFault, Way},
    trouble::FileTrouble,
    unheard::tell_unheard,
    watch::{FirstWindow, watch},
};

/// The name under which desktops know Letter.
pub const APP_ID: &str = "md.redstone.letter";
pub const APP_NAME: &str = "Letter";

/// What the outside world asks of the program.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    /// Shows the window, and in it what was clicked.
    Open(Option<Target>),
    /// Shows a new letter as a `mailto:` link asks for it.
    Write(String),
    CheckMail,
    /// Shows a notification, so that the user can see whether it works.
    Test,
    Quit,
    /// Another program needs Letter to end, as a setup program does. Letters
    /// that are leaving go out first.
    Leave,
    /// The icon beside the clock shall show this.
    Show(TrayState),
}

pub type Wishes = mpsc::UnboundedSender<Wish>;

/// What the icon beside the clock tells.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayState {
    /// Open cases, and alerts without a case that nobody opened.
    pub open: usize,
    pub accounts_not_read: usize,
    /// The file that names the accounts cannot be used.
    pub are_accounts_unknown: bool,
    pub language: String,
}
