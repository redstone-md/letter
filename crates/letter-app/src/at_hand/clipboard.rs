//! A code on the clipboard: out of its history and out of the cloud, and gone
//! after a few minutes.

use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::{Duration, Instant},
};

use arboard::Clipboard;
use futures::channel::oneshot;
use gpui::{App, ClipboardItem, Global, Task};

/// Long enough to find the page that asks, short enough that it is not pasted
/// into a chat by mistake an hour later.
const KEPT: Duration = Duration::from_secs(3 * 60);

struct Order {
    code: String,
    is_done: oneshot::Sender<bool>,
}

/// The thread that owns the clipboard while a code is on it. Some systems ask
/// the program that copied for the text at the moment of pasting.
#[derive(Default)]
struct Keeper {
    orders: Option<Sender<Order>>,
    /// Replaced by the next code, so an earlier one takes nothing away.
    way: Option<Task<()>>,
}

impl Global for Keeper {}

impl Keeper {
    fn send(&mut self, code: String) -> Option<oneshot::Receiver<bool>> {
        let (is_done, answer) = oneshot::channel();
        let order = Order { code, is_done };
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

/// Copies a code. Where the system cannot be told that it is a secret, it is
/// copied like any other text and still taken away again.
pub fn copy_code(code: String, cx: &mut App) {
    let answer = if belongs_to_window(cx) {
        None
    } else {
        cx.default_global::<Keeper>().send(code.clone())
    };
    let way = cx.spawn(async move |cx| {
        if let Some(answer) = answer
            && answer.await.unwrap_or(false)
        {
            return;
        }
        cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(code.clone())));
        cx.background_executor().timer(KEPT).await;
        cx.update(|cx| {
            let held = cx.read_from_clipboard().and_then(|item| item.text());
            if held.is_some_and(|held| held == code) {
                cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
            }
        });
    });
    cx.default_global::<Keeper>().way = Some(way);
}

/// Wayland gives the clipboard to the window that the user works in, and not
/// every desktop lets others have it.
fn belongs_to_window(cx: &App) -> bool {
    let is_wayland = cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty());
    is_wayland && cx.active_window().is_some()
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
        let copied = put(&mut clipboard, &order.code);
        let is_copied = copied
            .inspect_err(|error| tracing::debug!(%error, "the system took no code"))
            .is_ok();
        held = is_copied.then(|| (order.code, Instant::now() + KEPT));
        // Whoever asked may be gone.
        let _late = order.is_done.send(is_copied);
    }
}

fn put(clipboard: &mut Option<Clipboard>, code: &str) -> Result<(), arboard::Error> {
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
    set.text(code)
}

/// What the user copied in the meantime stays.
fn forget(clipboard: &mut Clipboard, code: &str) {
    if clipboard.get_text().is_ok_and(|held| held == code)
        && let Err(error) = clipboard.clear()
    {
        tracing::warn!(%error, "a code stays on the clipboard");
    }
}
