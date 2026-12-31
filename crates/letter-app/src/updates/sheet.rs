use gpui::{App, Context, Div, Entity, FocusHandle, ScrollHandle, Window, div, prelude::*, px};
use rust_i18n::t;

use super::notes::{Block, Notes};
use crate::{
    attention::{
        sheet::{Accept, ChooseNext, ChoosePrevious},
        sheet_frame::dialog_of,
    },
    session::Session,
    shared::{
        motion::Presence,
        palette::Palette,
        ui::{Button, SmoothScroll, TypeScale, dp},
    },
    workspace::Dismiss,
};

const WIDTH: f32 = 640.;
const KEY_CONTEXT: &str = "Sheet NewsSheet";
/// One press of an arrow.
const STEP: f32 = 80.;
/// What of the height of the window belongs to the edge, title and button.
const AROUND: f32 = 220.;
const TALLEST: f32 = 520.;
const LOWEST: f32 = 120.;

/// "What is new", in the words of the release.
pub struct NewsSheet {
    session: Entity<Session>,
    focus: FocusHandle,
    home: FocusHandle,
    presence: Presence,
    scroll: ScrollHandle,
    smooth: SmoothScroll,
}

impl NewsSheet {
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let scroll = ScrollHandle::new();
        Self {
            session,
            focus: cx.focus_handle(),
            home,
            presence: Presence::default(),
            smooth: SmoothScroll::new(&scroll),
            scroll,
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_open = session.read(cx).updates.news.is_open;
        if is_open == self.presence.is_open() {
            return;
        }
        self.presence
            .set(is_open, |this: &mut Self| &mut this.presence, cx);
        let held = is_open.then(|| self.focus.clone());
        session.update(cx, |session, _| session.held_focus = held);
        if is_open {
            self.scroll.set_offset(gpui::Point::default());
            window.focus(&self.focus, cx);
        } else if self.focus.contains_focused(window, cx) {
            window.focus(&self.home, cx);
        }
        cx.notify();
    }

    fn close(&self, cx: &mut Context<Self>) {
        self.session.update(cx, Session::close_news);
    }

    fn content(&self, title: String, notes: &Notes, room: f32, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let blocks = notes.blocks().iter().map(|block| drawn(block, palette));
        let text = div()
            .id("news-text")
            .track_scroll(&self.scroll)
            .max_h(dp((room - AROUND).clamp(LOWEST, TALLEST)))
            .overflow_y_scroll()
            .px(dp(24.))
            .py(dp(16.))
            .flex()
            .flex_col()
            .gap(dp(8.))
            .children(blocks);
        let close = Button::new("close-news", t!("updates.act.close"))
            .key("Esc")
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)));
        let end = |div: Div| {
            div.min_h(dp(56.))
                .px(dp(24.))
                .py(dp(12.))
                .flex()
                .flex_none()
                .items_center()
        };
        div()
            .flex()
            .flex_col()
            .type_body()
            .child(end(div()).child(div().type_heading().child(title)))
            .child(
                div()
                    .border_y_1()
                    .border_color(palette.border)
                    .child(self.smooth.wrap_faded(text, palette.surface).h_auto()),
            )
            .child(end(div()).justify_end().child(close))
    }
}

fn drawn(block: &Block, palette: Palette) -> Div {
    match block {
        Block::Heading(text) => div().pt(dp(8.)).type_heading().child(text.clone()),
        Block::Text(text) => div().child(text.clone()),
        Block::Item(depth, text) => div()
            .pl(dp(16. * *depth as f32))
            .flex()
            .gap(dp(8.))
            .child(div().flex_none().text_color(palette.muted).child("•"))
            .child(div().flex_1().min_w_0().child(text.clone())),
    }
}

impl Render for NewsSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.session.read(cx).updates.news.shown.clone();
        let Some((version, notes)) = shown.filter(|_| self.presence.is_mounted()) else {
            return div();
        };
        let room = window.viewport_size().height / window.rem_size() * 16.;
        let title = t!("updates.news_title", version = version).into_owned();
        let sheet = self.content(title.clone(), &notes, room, cx);
        let session = self.session.clone();
        let close = move |_: &mut Window, cx: &mut App| session.update(cx, Session::close_news);
        div()
            .absolute()
            .inset_0()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Accept, _, cx| this.close(cx)))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.close(cx)))
            .on_action(cx.listener(|this, _: &ChooseNext, window, cx| {
                this.smooth.glide_by(px(STEP), cx.entity_id(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &ChoosePrevious, window, cx| {
                this.smooth.glide_by(px(-STEP), cx.entity_id(), window, cx);
            }))
            .child(dialog_of(
                WIDTH,
                (title, sheet),
                self.presence.is_open(),
                &self.session,
                close,
                window,
                cx,
            ))
    }
}
