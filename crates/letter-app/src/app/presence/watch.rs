//! The one task that owns the window and the icon beside the clock.

use futures::{
    StreamExt as _,
    channel::mpsc::{self, UnboundedReceiver},
};
use gpui::{App, AsyncApp, Entity};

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
    session::Session,
};

/// Answers wishes until the user quits. Without a window at first when Letter
/// started together with the computer.
pub fn watch(
    session: Entity<Session>,
    (wishes, wished): (Wishes, UnboundedReceiver<Wish>),
    in_background: bool,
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
        desk.serve(wishes, wished, in_background, cx).await;
    })
    .detach();
}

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
        in_background: bool,
        cx: &mut AsyncApp,
    ) {
        let mut tray = Tray::new(&wishes)
            .inspect_err(|error| tracing::warn!(%error, "no icon beside the clock"))
            .ok();
        if !in_background {
            self.open(None, cx).await;
            if cx.update(|cx| cx.windows().is_empty()) {
                // Somebody waits for this window. A process that nobody sees
                // would only keep the next start from trying again.
                launch::fail();
                return cx.update(|cx| cx.quit());
            }
        }
        let mut successor = None;
        while let Some(wish) = wished.next().await {
            if let Wish::StartAgain(program) = &wish {
                successor = Some(program.clone());
            }
            match wish {
                Wish::Open(target) => self.open(target, cx).await,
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
                // Who gives letters up afterwards says only `Quit`, and still
                // wants the newer Letter.
                Wish::Quit | Wish::StartAgain(_) => {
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
        cx.update(|cx| match successor {
            Some(program) => {
                cx.set_restart_path(program);
                cx.restart();
            }
            None => cx.quit(),
        });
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
        let opening = cx.update(|cx| match cx.windows().first().copied() {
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
