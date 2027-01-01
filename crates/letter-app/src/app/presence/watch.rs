//! The one task that owns the window and the icon beside the clock.

use std::time::Duration;

use futures::{
    StreamExt as _,
    channel::mpsc::{self, UnboundedReceiver},
};
use gpui::{AnyWindowHandle, App, AsyncApp, Entity, WindowHandle};

#[cfg(target_os = "macos")]
use super::gpui_toast::Toasts;
#[cfg(target_os = "linux")]
use super::linux_toast::Toasts;
#[cfg(windows)]
use super::windows_toast::Toasts;
use super::{
    APP_NAME, Target, TrayState, Wish, Wishes, autostart,
    herald::{Errand, Errands, Herald},
    tray::Tray,
};
use crate::{
    app::launch::{self, open_window},
    session::{Session, writing::Rest},
    workspace::Workspace,
};

/// Whether the start opens the main window.
pub enum FirstWindow {
    /// Letter started together with the computer.
    Unwanted,
    /// With the small window that says so, if one stands there. It goes when
    /// the main one has come, so the program never stands without any.
    Wanted(Option<AnyWindowHandle>),
}

/// Answers wishes until the user quits.
pub fn watch(
    session: Entity<Session>,
    (wishes, wished): (Wishes, UnboundedReceiver<Wish>),
    first: FirstWindow,
    cx: &mut App,
) {
    let (errands, errands_given) = mpsc::unbounded();
    let toasts = Toasts::new(errands.clone(), cx);
    let on_change = errands.clone();
    cx.observe(&session, move |_, _| {
        let _closed = on_change.unbounded_send(Errand::Look);
    })
    .detach();
    // A file of a newer program cannot be written, so every alert would ring
    // again and again.
    if session.read(cx).services.work.needed_program().is_none() {
        let herald = Herald::new(session.clone(), wishes.clone(), toasts, cx);
        cx.spawn(async move |cx| herald.run(errands_given, cx).await)
            .detach();
    }
    cx.background_executor()
        .spawn(async { autostart::renew() })
        .detach();
    session.update(cx, |session, cx| session.read_autostart(cx));
    cx.spawn(async move |cx| {
        let desk = Desk {
            session,
            errands,
            state: TrayState::default(),
        };
        desk.serve(wishes, wished, first, cx).await;
    })
    .detach();
}

/// So many seconds a letter may take to its server before Letter ends for
/// another program. Else it goes on.
const LONGEST_SENDING: u64 = 80;
/// The same for letters that wait for their undo time or for the network. They
/// are safe on the disk.
const LONGEST_HOLDING: u64 = 30;

struct Desk {
    session: Entity<Session>,
    errands: Errands,
    state: TrayState,
}

impl Desk {
    async fn serve(
        mut self,
        wishes: Wishes,
        mut wished: UnboundedReceiver<Wish>,
        first: FirstWindow,
        cx: &mut AsyncApp,
    ) {
        let mut tray = Tray::new(&wishes)
            .inspect_err(|error| tracing::warn!(%error, "no icon beside the clock"))
            .ok();
        if let FirstWindow::Wanted(small) = first
            && !self.open_first(small, cx).await
        {
            // Somebody waits for this window. A process that nobody sees
            // would only keep the next start from trying again.
            launch::fail(launch::no_window());
            return cx.update(|cx| cx.quit());
        }
        while let Some(wish) = wished.next().await {
            match wish {
                Wish::Open(target) => self.open(target, cx).await,
                Wish::Write(link) => {
                    self.open(None, cx).await;
                    cx.update(|cx| {
                        self.session
                            .update(cx, |session, cx| session.write_from_link(&link, cx));
                    });
                }
                Wish::CheckMail => {
                    cx.update(|cx| self.session.update(cx, Session::synchronize));
                }
                Wish::Test => {
                    let _closed = self.errands.unbounded_send(Errand::Test);
                }
                Wish::Show(state) => {
                    self.state = state;
                    self.title_window(cx);
                    if let Some(tray) = &mut tray {
                        tray.show(self.state.clone());
                    }
                }
                Wish::Leave => self.leave_after_letters(&wishes, cx),
                Wish::Quit => {
                    let saving = cx.update(|cx| {
                        self.session
                            .update(cx, |session, cx| session.save_before_end(cx))
                    });
                    if saving.await {
                        break;
                    }
                    // It asks about the letters that would be lost.
                    self.open(None, cx).await;
                }
            }
        }
        // A second start gets no answer from here on, waits, and becomes the
        // first.
        drop(wished);
        drop(tray);
        cx.update(|cx| match self.session.read(cx).updates.successor() {
            Some(program) => {
                cx.set_restart_path(program);
                cx.restart();
            }
            None => cx.quit(),
        });
    }

    /// A letter whose sending is cut off may arrive or not, and one in its undo
    /// time would wait for the next start.
    fn leave_after_letters(&self, wishes: &Wishes, cx: &mut AsyncApp) {
        let waiting = cx.update(|cx| self.session.read(cx).services.dispatch.clone());
        let wishes = wishes.clone();
        cx.spawn(async move |cx| {
            let executor = cx.background_executor().clone();
            for seconds in 0..LONGEST_SENDING {
                let dispatch = waiting.clone();
                let looking = executor.spawn(async move { dispatch.unsent() });
                let rest = match looking.await {
                    Ok(letters) => Rest::of(&letters),
                    // Quitting looks after what can be saved.
                    Err(_) => Rest::Nothing,
                };
                let is_over = match rest {
                    Rest::Nothing => true,
                    Rest::Held => seconds >= LONGEST_HOLDING,
                    Rest::Sending => false,
                };
                if is_over {
                    let _closed = wishes.unbounded_send(Wish::Quit);
                    return;
                }
                executor.timer(Duration::from_secs(1)).await;
            }
            tracing::warn!("Letter goes on, because a letter is still being sent");
        })
        .detach();
    }

    /// False when it did not open.
    async fn open_first(&self, small: Option<AnyWindowHandle>, cx: &mut AsyncApp) -> bool {
        self.open(None, cx).await;
        cx.update(|cx| {
            let is_there = main_window(cx).is_some();
            if let Some(small) = small.filter(|_| is_there) {
                // An error says that the user has closed it already.
                let _gone = small.update(cx, |_, window, _| window.remove_window());
            }
            is_there
        })
    }

    /// Waits for the window, so that the next wish finds it instead of opening
    /// another one.
    async fn open(&self, target: Option<Target>, cx: &mut AsyncApp) {
        if let Some(target) = target {
            cx.update(|cx| {
                self.session
                    .update(cx, |session, cx| session.open_target(&target, cx));
            });
        }
        let opening = cx.update(|cx| match main_window(cx) {
            Some(window) => {
                let raised = window.update(cx, |_, window, _| window.activate_window());
                if let Err(error) = raised {
                    tracing::warn!(%error, "the window was not raised");
                }
                None
            }
            None => Some(open_window(&self.session, cx)),
        });
        if let Some(opening) = opening
            && let Err(error) = opening.await
        {
            tracing::error!(%error, "cannot open a window");
        }
        self.title_window(cx);
        cx.update(|cx| cx.activate(true));
    }

    fn title_window(&self, cx: &mut AsyncApp) {
        let title = match self.state.open {
            0 => APP_NAME.to_owned(),
            open => format!("({open}) {APP_NAME}"),
        };
        cx.update(|cx| {
            for window in cx.windows() {
                let titled = window.update(cx, |_, window, _| window.set_window_title(&title));
                if let Err(error) = titled {
                    tracing::debug!(%error, "the window is gone");
                }
            }
        });
    }
}

fn main_window(cx: &App) -> Option<WindowHandle<Workspace>> {
    let windows = cx.windows();
    windows.iter().find_map(AnyWindowHandle::downcast)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Empty, TestAppContext, WindowOptions, prelude::*};
    use letter_settings::Settings;

    use super::*;
    use crate::app::services::Services;

    #[gpui::test]
    async fn one_main_window_takes_the_place_of_the_small_one(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let small =
            cx.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Empty)));
        let small = small.await.expect("a window");
        let settings = Settings::default();
        let services = Services::demo(&settings).expect("sample mail");
        let session = cx.new(|cx| Session::new(Arc::new(services), settings, cx));
        let desk = Desk {
            session,
            errands: mpsc::unbounded().0,
            state: TrayState::default(),
        };
        assert!(
            desk.open_first(Some(small.into()), &mut cx.to_async())
                .await
        );
        // A wish that waited meanwhile finds it.
        desk.open(None, &mut cx.to_async()).await;
        cx.run_until_parked();
        let windows = cx.windows();
        assert_eq!(windows.len(), 1);
        assert!(windows[0].downcast::<Workspace>().is_some());
    }
}
