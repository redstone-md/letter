//! Opens pages in the browser, and says when none took them.

use std::{io, sync::Arc, time::Duration};

use gpui::{App, AppContext as _, Global};
use url::Url;

/// A program that fails says so within this time. One that goes on running is
/// the browser.
const PATIENCE: Duration = Duration::from_secs(3);

type Opening = dyn Fn(&Url) -> io::Result<()> + Send + Sync;

/// How pages are opened. Without one it is left to the interface, which tells
/// nobody whether that worked.
#[derive(Clone)]
struct Opener(Arc<Opening>);

impl Global for Opener {}

/// The page that no browser took. It stays until the user has seen it.
#[derive(Default)]
pub struct Unopened(pub Option<Url>);

impl Global for Unopened {}

/// Opens pages with the browser of this computer from now on.
pub fn use_system_browser(cx: &mut App) {
    open_with(in_browser, cx);
}

pub fn open_with(open: impl Fn(&Url) -> io::Result<()> + Send + Sync + 'static, cx: &mut App) {
    cx.set_global(Opener(Arc::new(open)));
}

/// Opens an address in the browser, or in the mail program of the system.
/// Mail is full of addresses that would start something else.
pub fn open_page(address: &str, cx: &mut App) {
    let Some(page) = harmless(address) else {
        tracing::warn!("an address that is no page was not opened");
        return;
    };
    let Some(Opener(open)) = cx.try_global::<Opener>().cloned() else {
        return cx.open_url(page.as_str());
    };
    forget_unopened(cx);
    let asked = page.clone();
    // Starting a program takes a while.
    let opening = cx.background_spawn(async move { open(&asked) });
    cx.spawn(async move |cx| {
        if let Err(error) = opening.await {
            // The words of the error may repeat the address.
            tracing::warn!(kind = ?error.kind(), "a page did not open");
            cx.update(|cx| cx.set_global(Unopened(Some(page))));
        }
    })
    .detach();
}

pub fn forget_unopened(cx: &mut App) {
    if unopened(cx).is_some() {
        cx.set_global(Unopened(None));
    }
}

pub fn unopened(cx: &App) -> Option<&Url> {
    cx.try_global::<Unopened>()?.0.as_ref()
}

fn harmless(address: &str) -> Option<Url> {
    let page = Url::parse(address.trim()).ok()?;
    matches!(page.scheme(), "http" | "https" | "mailto").then_some(page)
}

/// The address is always an argument of its own, never a part of a command.
fn in_browser(page: &Url) -> io::Result<()> {
    // Windows opens addresses through the shell of the system, which can fail
    // without a word outside of the main thread. The browser is started itself.
    #[cfg(windows)]
    if page.scheme() != "mailto" && webbrowser::open(page.as_str()).is_ok() {
        return Ok(());
    }
    if cfg!(target_os = "macos") {
        open::that_detached(page.as_str())
    } else {
        open::that_detached_with_timeout(page.as_str(), PATIENCE)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use gpui::TestAppContext;

    use super::*;

    #[gpui::test]
    fn a_page_that_does_not_open_is_remembered(cx: &mut TestAppContext) {
        let asked = Arc::<Mutex<Vec<String>>>::default();
        let seen = asked.clone();
        cx.update(|cx| {
            open_with(
                move |page| {
                    seen.lock().expect("a list").push(page.to_string());
                    Err(io::ErrorKind::NotFound.into())
                },
                cx,
            );
            for address in ["file:///etc/passwd", "ms-msdt:/id", "calc.exe", "-e"] {
                open_page(address, cx);
            }
        });
        cx.run_until_parked();
        assert!(asked.lock().expect("a list").is_empty());
        assert!(cx.update(|cx| unopened(cx).is_none()));

        cx.update(|cx| open_page("https://host.example/a\"&calc", cx));
        cx.run_until_parked();
        let page = "https://host.example/a%22&calc";
        assert_eq!(*asked.lock().expect("a list"), [page]);
        assert_eq!(
            cx.update(|cx| unopened(cx).map(Url::to_string)).as_deref(),
            Some(page)
        );
    }
}
