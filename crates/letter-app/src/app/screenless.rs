//! The time without a window, which is most of the day.

use std::time::Duration;

use gpui::{App, Entity, GraphicalEnvironment, Task, WindowingRequest};

use super::memory;
use crate::session::Session;

/// Who closes the window by mistake opens it again within this time, and it
/// comes at once.
const LINGERING: Duration = Duration::from_secs(120);

/// Whether the graphics card is let go of. On Linux the text that was copied
/// last goes with the connection to the screen, and on macOS the icon in the
/// dock would vanish.
pub const LETS_GO: bool = cfg!(windows);

/// Keeps nothing for the screen once the last window is closed.
pub fn rest(session: &Entity<Session>, cx: &mut App) {
    session.update(cx, |session, _| session.lose_window());
    cx.spawn(async move |cx| {
        cx.background_executor().timer(LINGERING).await;
        let released = cx.update(|cx| {
            if !LETS_GO || !cx.windows().is_empty() || cx.graphical_environment().is_none() {
                return Task::ready(Ok(()));
            }
            cx.request_windowing(WindowingRequest::Headless)
        });
        if let Err(error) = released.await {
            tracing::warn!(%error, "the graphics card is kept");
        }
        memory::give_back();
    })
    .detach();
}

/// Everything that a window needs, before one opens.
pub fn wake(session: &Entity<Session>, cx: &mut App) {
    if LETS_GO && cx.graphical_environment().is_none() {
        // On Windows it is done when this returns. A window that cannot be
        // opened without it says so itself.
        let windowed = WindowingRequest::Windowed(GraphicalEnvironment::detect());
        cx.request_windowing(windowed).detach();
    }
    session.update(cx, Session::find_window);
}
