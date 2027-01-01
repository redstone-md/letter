//! The time between the start and the main window.

use std::time::Duration;

use futures::future::{Either, select};
use gpui::{
    AnyWindowHandle, App, AsyncApp, Bounds, Context, Task, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use rust_i18n::t;

use super::{
    launch,
    presence::{APP_ID, APP_NAME},
};
use crate::shared::{assets::FONT_FAMILY, palette::Palette, ui::Working};

/// An ordinary start is over by then. A window of its own costs about as much
/// time as the main one.
const LATE: Duration = Duration::from_millis(800);

struct Opening;

impl Render for Opening {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.surface)
            .text_color(palette.text)
            .font_family(FONT_FAMILY)
            .child(Working::new("opening", t!("start.opening").into_owned()))
    }
}

/// Hands on what was `made` beside the interface, with the small window that
/// stands there if it took long. `palette` gives the colours of that window;
/// without it nobody waits for one. A fault ends the program.
pub fn prepare<T: Unpin + 'static>(
    made: Task<anyhow::Result<T>>,
    palette: Option<impl FnOnce() -> Option<Palette> + 'static>,
    cx: &mut App,
    then: impl FnOnce(T, Option<AnyWindowHandle>, &mut App) + 'static,
) {
    cx.spawn(async move |cx| {
        let late = cx.background_executor().timer(LATE);
        let (made, window) = match (palette, select(made, late).await) {
            (_, Either::Left((made, _))) => (made, None),
            (None, Either::Right((_, made))) => (made.await, None),
            (Some(palette), Either::Right((_, made))) => {
                let window = show(palette, cx).await;
                (made.await, window)
            }
        };
        cx.update(|cx| match made {
            Ok(made) => then(made, window, cx),
            Err(error) => {
                launch::fail(error);
                cx.quit();
            }
        });
    })
    .detach();
}

/// Who closes it only hides it: the start goes on.
async fn show(
    palette: impl FnOnce() -> Option<Palette>,
    cx: &mut AsyncApp,
) -> Option<AnyWindowHandle> {
    let opening = cx.update(|cx| {
        // At once, as nothing has a colour yet.
        palette()?.change_to(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(440.), px(170.)),
                cx,
            ))),
            app_id: Some(APP_ID.into()),
            ..WindowOptions::default()
        };
        let opening = cx.open_window(options, |window, cx| {
            window.set_window_title(APP_NAME);
            cx.new(|_| Opening)
        });
        cx.activate(true);
        Some(opening)
    });
    let opened = opening?.await;
    let opened = opened.inspect_err(|error| tracing::warn!(%error, "the start is not shown"));
    opened.ok().map(Into::into)
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, path::Path, rc::Rc};

    use anyhow::anyhow;
    use gpui::TestAppContext;
    use letter_settings::ThemeCatalog;

    use super::*;

    type Colours = fn() -> Option<Palette>;

    fn paper() -> Option<Palette> {
        let themes = ThemeCatalog::load(Path::new("none"));
        themes.all().first().map(Palette::from)
    }

    #[gpui::test]
    fn a_fault_before_the_window_ends_the_program_with_its_words(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let made = Task::ready(Err::<(), _>(anyhow!("the disk is gone")));
            prepare(made, Some(paper), cx, |(), _, _| panic!("nothing was made"));
        });
        cx.run_until_parked();
        let fault = launch::outcome().expect_err("a fault");
        assert_eq!(fault.to_string(), "the disk is gone");
        assert!(cx.windows().is_empty());
    }

    #[gpui::test]
    fn only_who_waits_long_for_a_window_sees_that_one_comes(cx: &mut TestAppContext) {
        for (palette, windows) in [(Some(paper as Colours), 1), (None, 0)] {
            let before = cx.windows().len();
            let handed = Rc::new(Cell::new(None));
            let given = handed.clone();
            cx.update(|cx| {
                let end = cx.background_executor().timer(LATE * 2);
                let made = cx.background_spawn(async move {
                    end.await;
                    Ok(())
                });
                prepare(made, palette, cx, move |(), window, _| {
                    given.set(Some(window))
                });
            });
            cx.run_until_parked();
            assert_eq!(cx.windows().len(), before, "too early");
            cx.executor().advance_clock(LATE);
            cx.run_until_parked();
            assert_eq!(cx.windows().len() - before, windows);
            assert!(handed.get().is_none());
            cx.executor().advance_clock(LATE);
            cx.run_until_parked();
            let window = handed.get().expect("it was made");
            assert_eq!(window.is_some(), windows == 1);
        }
    }
}
