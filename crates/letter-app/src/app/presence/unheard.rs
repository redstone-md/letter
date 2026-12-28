//! What a second start shows when the running Letter does not answer.

use gpui::{App, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px, size};
use rust_i18n::t;

use super::{APP_ID, APP_NAME};
use crate::shared::{
    assets::{Assets, FONT_FAMILY},
    ui::Button,
};

struct Unheard;

impl Render for Unheard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .flex_col()
            .justify_between()
            .bg(gpui::white())
            .text_color(gpui::black())
            .font_family(FONT_FAMILY)
            .text_size(px(14.))
            .child(t!("alert.unheard").into_owned())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .child(Button::new("close", t!("action.close")).on_click(|_, _, cx| cx.quit())),
            )
    }
}

/// Says so in a small window, instead of ending as if nothing had happened.
pub fn tell_unheard() {
    let application = gpui_platform::application().with_assets(Assets);
    application.run(|cx: &mut App| {
        if let Err(error) = Assets::load_fonts(cx) {
            tracing::warn!(%error, "using the system font");
        }
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(440.), px(170.)),
                cx,
            ))),
            app_id: Some(APP_ID.into()),
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            window.set_window_title(APP_NAME);
            cx.new(|_| Unheard)
        });
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                tracing::error!(%error, "cannot open a window");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
