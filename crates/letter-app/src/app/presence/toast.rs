//! What every desktop gets: a card, and what became of it.

use std::time::Duration;

use chrono::{DateTime, Utc};
use futures::future::{Either, select};
use gpui::AsyncApp;
use thiserror::Error;

/// Some notification servers never answer.
const PATIENCE: Duration = Duration::from_secs(10);

/// The buttons of a card. A click on the card itself has no name.
pub(super) const LATER: &str = "later";
pub(super) const COPY: &str = "copy";
pub(super) const DONE: &str = "done";

/// A notification with its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Card {
    pub tag: String,
    pub title: String,
    pub body: String,
    /// Name and label of the buttons beside "Open".
    pub buttons: Vec<(&'static str, String)>,
    pub is_silent: bool,
    /// It speaks of something that is worth nothing after this moment, such as
    /// a code. The user waits for it, so it does not have to stay until
    /// somebody closes it.
    pub until: Option<DateTime<Utc>>,
}

/// How a notification was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    #[cfg_attr(
        target_os = "macos",
        expect(dead_code, reason = "macOS plays no sound")
    )]
    Usual,
    /// The desktop took it, but this way knows no sound.
    WithoutSound,
}

/// Why the desktop shows nothing.
#[cfg_attr(target_os = "macos", expect(dead_code, reason = "macOS does not tell"))]
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ToastFault {
    /// Only Windows tells.
    #[cfg(windows)]
    #[error("the desktop shows no notifications of Letter")]
    SwitchedOff,
    #[error("the desktop did not answer")]
    NoAnswer,
    #[error("the desktop refused: {0}")]
    Refused(String),
    /// Not the desktop fails but the files that say what has to be told.
    #[error("what has to be told is not known: {0}")]
    Unknown(String),
}

/// Waits for the desktop, but not for ever.
#[cfg_attr(target_os = "macos", expect(dead_code, reason = "macOS does not tell"))]
pub(super) async fn in_time(
    shown: impl Future<Output = Result<Way, ToastFault>>,
    cx: &AsyncApp,
) -> Result<Way, ToastFault> {
    let limit = cx.background_executor().timer(PATIENCE);
    match select(Box::pin(shown), limit).await {
        Either::Left((shown, _)) => shown,
        Either::Right(_) => Err(ToastFault::NoAnswer),
    }
}
