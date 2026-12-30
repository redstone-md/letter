//! Which Letter this is, and whose work it rests on.

use std::sync::Arc;

use gpui::{Context, UniformListScrollHandle, Window, div, prelude::*, uniform_list};
use rust_i18n::t;

use super::{licences, row::row};
use crate::shared::{
    palette::Palette,
    ui::{Button, SmoothScroll, TypeScale, dp, section_title},
};

/// The part of the settings page about the program itself.
pub struct AboutSection {
    /// The notices as lines, once somebody asked for them.
    licences: Option<Arc<[String]>>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
}

impl AboutSection {
    pub fn new() -> Self {
        let scroll = UniformListScrollHandle::new();
        let smooth = SmoothScroll::uniform(&scroll);
        Self {
            licences: None,
            smooth,
            scroll,
        }
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.licences = match self.licences {
            Some(_) => None,
            None => Some(licences::lines().collect()),
        };
        cx.notify();
    }
}

impl Render for AboutSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let label = if self.licences.is_some() {
            t!("about.hide")
        } else {
            t!("about.show")
        };
        let button =
            Button::new("licences", label).on_click(cx.listener(|this, _, _, cx| this.toggle(cx)));
        let notices = self.licences.clone().map(|lines| {
            let list = uniform_list("licence-lines", lines.len(), move |range, _, _| {
                let shown = lines.get(range).unwrap_or_default().iter();
                shown
                    .map(|line| div().h(dp(18.)).whitespace_nowrap().child(line.clone()))
                    .collect::<Vec<_>>()
            });
            let list = list.track_scroll(&self.scroll).size_full().px(dp(12.));
            div()
                .debug_selector(|| "licence-text".into())
                .mt(dp(8.))
                .h(dp(320.))
                .bg(palette.raised)
                .type_note()
                .text_color(palette.muted)
                .child(self.smooth.wrap_faded(list, palette.raised))
        });
        div()
            .child(section_title(t!("about.title").into_owned(), cx))
            .child(row(
                t!("about.version").into_owned(),
                None,
                env!("CARGO_PKG_VERSION"),
                cx,
            ))
            .child(row(
                t!("about.licences").into_owned(),
                Some(t!("about.licences_hint").into_owned().into()),
                div().debug_selector(|| "licences".into()).child(button),
                cx,
            ))
            .children(notices)
    }
}
