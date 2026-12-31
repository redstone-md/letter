//! Which Letter this is, and whose work it rests on.

use std::sync::Arc;

use gpui::{Context, Entity, UniformListScrollHandle, Window, div, prelude::*, uniform_list};
use rust_i18n::t;

use super::{licences, row::row};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, SmoothScroll, TypeScale, dp, section_title},
    },
};

/// The part of the settings page about the program itself.
pub struct AboutSection {
    session: Entity<Session>,
    /// The notices as lines, once somebody asked for them.
    licences: Option<Arc<[String]>>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
}

impl AboutSection {
    pub fn new(session: Entity<Session>) -> Self {
        let scroll = UniformListScrollHandle::new();
        let smooth = SmoothScroll::uniform(&scroll);
        Self {
            session,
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
        let act = |id: &'static str, label, act: fn(&mut Session, &mut Context<Session>)| {
            let act = cx.listener(move |this: &mut Self, _, _, cx| this.session.update(cx, act));
            Button::new(id, label).on_click(act)
        };
        let tour = act(
            "tour",
            t!("welcome.reading.tour_go"),
            Session::start_example,
        );
        // The example has nothing to set up.
        let is_example = self.session.read(cx).is_example();
        let again = (!is_example).then(|| {
            let begin = t!("welcome.again.setup_go");
            row(
                t!("welcome.again.setup").into_owned(),
                Some(t!("welcome.again.setup_hint").into_owned().into()),
                act("setup-again", begin, Session::set_up_again),
                cx,
            )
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
                t!("welcome.reading.tour").into_owned(),
                Some(t!("welcome.reading.tour_more").into_owned().into()),
                tour,
                cx,
            ))
            .children(again)
            .child(row(
                t!("welcome.again.intro").into_owned(),
                None,
                act("intro", t!("welcome.again.intro_go"), Session::play_intro),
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
