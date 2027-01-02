use std::time::Duration;

use gpui::{AnyView, App, Entity, SharedString, Window, div, prelude::*, px};

use super::measure::{TypeScale, dp};
use crate::shared::{assets::FONT_FAMILY, palette::Palette};

pub const TOOLTIP_DELAY: Duration = Duration::from_millis(400);

/// What an element does, and the key that does the same.
pub struct Tooltip {
    text: SharedString,
    key: Option<SharedString>,
}

impl Tooltip {
    pub fn of(
        text: impl Into<SharedString>,
        key: Option<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        let text = text.into();
        move |_, cx| {
            let tooltip = Self {
                text: text.clone(),
                key: key.clone(),
            };
            cx.new(|_| tooltip).into()
        }
    }

    /// What changes while somebody reads it, a number for example. GPUI builds
    /// a tooltip once, when it appears.
    pub fn following<T: 'static, W: Fn(&T) -> String + Clone + 'static>(
        source: &Entity<T>,
        words: W,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + use<T, W> + 'static {
        let source = source.clone();
        move |_, cx| {
            let (source, words) = (source.clone(), words.clone());
            let tooltip = cx.new(|cx| {
                let text = words(source.read(cx)).into();
                cx.observe(&source, move |tooltip: &mut Self, source, cx| {
                    let now = words(source.read(cx));
                    if *tooltip.text != *now {
                        tooltip.text = now.into();
                        cx.notify();
                    }
                })
                .detach();
                Self { text, key: None }
            });
            tooltip.into()
        }
    }
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .max_w(px(360.))
            .px(dp(8.))
            .py(dp(4.))
            .flex()
            .gap(dp(8.))
            .rounded(px(6.))
            .bg(palette.note)
            .text_color(gpui::white())
            .font_family(FONT_FAMILY)
            .type_note()
            .child(div().min_w_0().child(self.text.clone()))
            .children(
                self.key
                    .clone()
                    .map(|key| div().flex_none().opacity(0.75).child(key)),
            )
    }
}
