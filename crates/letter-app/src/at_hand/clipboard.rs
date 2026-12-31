//! A code on the clipboard: out of its history and out of the cloud, and gone
//! after a few minutes.

use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::{Duration, Instant},
};

use arboard::Clipboard;
use futures::channel::oneshot;
use gpui::{
    AnyWindowHandle, App, AppContext as _, ClipboardItem, Context, Entity, Global, Subscription,
    Task,
};

/// Long enough to find the page that asks, short enough that it is not pasted
/// into a chat by mistake an hour later.
const KEPT: Duration = Duration::from_secs(3 * 60);

/// When a code leaves the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stay {
    Minutes,
    /// This desktop lets nobody change it from the background, so it goes when
    /// the user comes back to Letter.
    UntilReturn,
}

struct Order {
    code: String,
    /// The window is there to copy it, if the system does not take it from the
    /// background.
    has_window: bool,
    is_done: oneshot::Sender<bool>,
}

/// The thread that owns the clipboard while a code is on it. Some systems ask
/// the program that copied for the text at the moment of pasting.
#[derive(Default)]
struct Keeper {
    orders: Option<Sender<Order>>,
    /// Replaced by the next code, so an earlier one takes nothing away.
    way: Option<Task<()>>,
    waiting: Option<Entity<Waiting>>,
}

impl Global for Keeper {}

impl Keeper {
    fn send(&mut self, code: String, has_window: bool) -> Option<oneshot::Receiver<bool>> {
        let (is_done, answer) = oneshot::channel();
        let order = Order {
            code,
            has_window,
            is_done,
        };
        let orders = match self.orders.take() {
            Some(orders) => orders,
            None => {
                let (orders, taken) = channel();
                let thread = std::thread::Builder::new().name("clipboard".into());
                let started = thread.spawn(move || keep(&taken));
                if let Err(error) = started {
                    tracing::warn!(%error, "codes are copied like any other text");
                    return None;
                }
                orders
            }
        };
        let is_sent = orders.send(order).is_ok();
        self.orders = is_sent.then_some(orders);
        is_sent.then_some(answer)
    }
}

/// Copies a code and tells how long it stays. Where the system cannot be told
/// that it is a secret, it is copied like any other text and still taken away
/// again.
pub fn copy_code(code: String, cx: &mut App, then: impl FnOnce(Stay, &mut App) + 'static) {
    // On Wayland only the window that the user works in may change the
    // clipboard, unless the desktop lets programs do it from the background.
    let window = cx.active_window().filter(|_| is_wayland());
    let keeper = cx.default_global::<Keeper>();
    keeper.waiting = None;
    let answer = keeper.send(code.clone(), window.is_some());
    let way = cx.spawn(async move |cx| {
        if let Some(answer) = answer
            && answer.await.unwrap_or(false)
        {
            cx.update(|cx| then(Stay::Minutes, cx));
            return;
        }
        cx.update(|cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
            let stay = if is_wayland() {
                Stay::UntilReturn
            } else {
                Stay::Minutes
            };
            then(stay, cx);
        });
        cx.background_executor().timer(KEPT).await;
        cx.update(|cx| match window {
            Some(window) if cx.active_window().is_none() => wait_for(window, code, cx),
            _ => take_back(&code, cx),
        });
    });
    cx.default_global::<Keeper>().way = Some(way);
}

fn is_wayland() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// A code that goes as soon as the window is in front again.
struct Waiting {
    _return: Subscription,
}

fn wait_for(window: AnyWindowHandle, code: String, cx: &mut App) {
    let waiting = window.update(cx, |_, window, cx| {
        cx.new(|cx: &mut Context<Waiting>| {
            let mut code = Some(code);
            let on_return = cx.observe_window_activation(window, move |_, window, cx| {
                if window.is_window_active()
                    && let Some(code) = code.take()
                {
                    take_back(&code, cx);
                }
            });
            Waiting { _return: on_return }
        })
    });
    // Without its window the program has nothing on the clipboard any more.
    cx.default_global::<Keeper>().waiting = waiting.ok();
}

/// What the user copied in the meantime stays.
fn take_back(code: &str, cx: &mut App) {
    let held = cx.read_from_clipboard().and_then(|item| item.text());
    if held.is_some_and(|held| held == code) {
        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    }
}

fn keep(orders: &Receiver<Order>) {
    let mut clipboard: Option<Clipboard> = None;
    let mut held: Option<(String, Instant)> = None;
    loop {
        let order = match &held {
            None => match orders.recv() {
                Ok(order) => order,
                Err(_) => return,
            },
            Some((code, until)) => {
                let left = until.saturating_duration_since(Instant::now());
                match orders.recv_timeout(left) {
                    Ok(order) => order,
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some(clipboard) = &mut clipboard {
                            forget(clipboard, code);
                        }
                        held = None;
                        continue;
                    }
                }
            }
        };
        let copied = put(&mut clipboard, &order);
        let is_copied = copied
            .inspect_err(|error| tracing::debug!(%error, "the system took no code"))
            .is_ok();
        held = is_copied.then(|| (order.code, Instant::now() + KEPT));
        // Whoever asked may be gone.
        let _late = order.is_done.send(is_copied);
    }
}

fn put(clipboard: &mut Option<Clipboard>, order: &Order) -> Result<(), arboard::Error> {
    if order.has_window && !works_from_background() {
        return Err(arboard::Error::ClipboardNotSupported);
    }
    let clipboard = match clipboard {
        Some(clipboard) => clipboard,
        None => clipboard.insert(Clipboard::new()?),
    };
    let set = clipboard.set();
    #[cfg(windows)]
    let set = {
        use arboard::SetExtWindows;
        set.exclude_from_monitoring()
            .exclude_from_cloud()
            .exclude_from_history()
    };
    #[cfg(target_os = "macos")]
    let set = arboard::SetExtApple::exclude_from_history(set);
    #[cfg(target_os = "linux")]
    let set = arboard::SetExtLinux::exclude_from_history(set);
    set.text(order.code.as_str())
}

/// Without this protocol the clipboard library turns to X11, and what it copies
/// there may never reach the programs of a Wayland desktop.
#[cfg(target_os = "linux")]
fn works_from_background() -> bool {
    wl_clipboard_rs::utils::is_primary_selection_supported().is_ok()
}

#[cfg(not(target_os = "linux"))]
fn works_from_background() -> bool {
    true
}

/// What the user copied in the meantime stays.
fn forget(clipboard: &mut Clipboard, code: &str) {
    if clipboard.get_text().is_ok_and(|held| held == code)
        && let Err(error) = clipboard.clear()
    {
        tracing::warn!(%error, "a code stays on the clipboard");
    }
}
