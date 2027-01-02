//! Everything that Letter does right now, above the foot of the sidebar. What
//! ends while somebody looks keeps its row, so nothing slides under the mouse.

use gpui::{
    Anchor, App, Context, Entity, EventEmitter, FocusHandle, KeyBinding, Pixels, ScrollHandle,
    Window, actions, anchored, deferred, div, point, prelude::*, px,
};
use rust_i18n::t;

use super::doing_row::{ROW, Row};
use crate::{
    accounts::summary,
    attention::TextLink,
    session::{Page, Session, doing::doing},
    shared::{
        palette::Palette,
        ui::{SmoothScroll, TypeScale, dp, float_shadow},
    },
};

/// "Sheet" keeps the letters of the page away: they decide about mail.
const CONTEXT: &str = "Doing Sheet";
/// The longest fault of a server fits into two lines, in nearly every language.
const WIDTH: f32 = 380.;
/// How much of the window it may cover.
const TALLEST: f32 = 0.6;
const TITLE: f32 = 40.;
/// Two lines of words, also while one is enough: rows stand on it.
const FOOT: f32 = 48.;

actions!(doing, [Close]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Close, Some("Doing"))]);
}

/// The panel wants to go; its owner drops it.
pub struct PanelClosed;

pub struct DoingPanel {
    session: Entity<Session>,
    rows: Vec<Row>,
    /// Where it was opened. Another page ends it.
    page: Page,
    focus: FocusHandle,
    /// Has the keyboard again afterwards.
    home: Option<FocusHandle>,
    scroll: ScrollHandle,
    smooth: SmoothScroll,
}

impl EventEmitter<PanelClosed> for DoingPanel {}

impl DoingPanel {
    /// Takes the keyboard until it is closed.
    pub fn open(session: &Entity<Session>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let (focus, home) = (cx.focus_handle(), window.focused(cx));
        window.focus(&focus, cx);
        session.update(cx, |session, _| session.held_focus = Some(focus.clone()));
        let scroll = ScrollHandle::new();
        cx.new(|cx| {
            cx.observe_in(session, window, Self::follow).detach();
            // A window that is closed asks nobody to close what it shows.
            cx.on_release(|this: &mut Self, cx| this.let_go(cx))
                .detach();
            let mut panel = Self {
                session: session.clone(),
                rows: Vec::new(),
                page: session.read(cx).page,
                focus,
                home,
                smooth: SmoothScroll::new(&scroll),
                scroll,
            };
            panel.renew(window, cx);
            panel
        })
    }

    fn follow(&mut self, session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) {
        if session.read(cx).page != self.page {
            return self.close(window, cx);
        }
        self.renew(window, cx);
        cx.notify();
    }

    /// Known rows stay where they are. The panel grows upwards, so new ones
    /// come above them.
    fn renew(&mut self, window: &Window, cx: &App) {
        let session = self.session.read(cx);
        let mut works = doing(session);
        for row in &mut self.rows {
            row.renew(session, &mut works);
        }
        if works.is_empty() {
            return;
        }
        let has_rows = !self.rows.is_empty();
        let new = works.into_iter().map(|work| Row::new(session, work));
        self.rows.splice(0..0, new.collect::<Vec<_>>());
        if has_rows {
            self.keep_rows(window);
        }
    }

    /// A panel that grows no more keeps its rows by what is hidden below them.
    fn keep_rows(&self, window: &Window) {
        let below = self.scroll.max_offset().y + self.scroll.offset().y;
        let all = dp(ROW * self.rows.len() as f32).to_pixels(window.rem_size());
        let hidden = (all - Self::room(window)).max(px(0.));
        let top = (below - hidden).min(px(0.));
        self.scroll.set_offset(point(px(0.), top));
    }

    /// How high the rows may stand together.
    fn room(window: &Window) -> Pixels {
        let around = dp(TITLE + FOOT).to_pixels(window.rem_size());
        window.viewport_size().height * TALLEST - around
    }

    fn let_go(&self, cx: &mut App) {
        self.session.update(cx, |session, _| {
            if session.held_focus.as_ref() == Some(&self.focus) {
                session.held_focus = None;
            }
        });
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(cx);
        if self.focus.contains_focused(window, cx)
            && let Some(home) = self.home.take()
        {
            window.focus(&home, cx);
        }
        cx.emit(PanelClosed);
    }

    fn panel(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let rows = self.rows.iter().enumerate();
        let rows = div()
            .id("doing-rows")
            .track_scroll(&self.scroll)
            .max_h(Self::room(window))
            .overflow_y_scroll()
            .px(dp(12.))
            .flex()
            .flex_col()
            .children(rows.map(|(index, row)| row.draw(index, &self.session, cx)));
        let onward = cx.listener(|this, _, window, cx| {
            this.close(window, cx);
            this.session
                .update(cx, |session, cx| session.show(Page::Accounts, cx));
        });
        let foot = div()
            .h(dp(FOOT))
            .flex_none()
            .px(dp(12.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .border_t_1()
            .border_color(palette.border)
            .type_note()
            .text_color(palette.muted)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_clamp(2)
                    .child(summary(self.session.read(cx))),
            )
            .child(TextLink::new("doing-accounts", t!("view.accounts"), onward));
        div()
            .id("doing")
            .debug_selector(|| "doing-panel".into())
            .role(gpui::Role::Dialog)
            .aria_label(t!("doing.title"))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
            .occlude()
            .mb(dp(8.))
            .w(dp(WIDTH))
            .flex()
            .flex_col()
            .rounded(px(10.))
            .border_1()
            .border_color(palette.border_strong)
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .text_color(palette.text)
            .child(
                div()
                    .h(dp(TITLE))
                    .px(dp(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(t!("doing.title")),
            )
            .children(
                (!self.rows.is_empty())
                    .then(|| self.smooth.wrap_faded(rows, palette.surface).h_auto()),
            )
            .child(foot)
    }
}

impl Render for DoingPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // It takes the press, so that one on the words below only closes.
        let rest = div()
            .id("doing-rest")
            .w(window.viewport_size().width)
            .h(window.viewport_size().height)
            .occlude()
            .on_any_mouse_down(cx.listener(|this, _, window, cx| this.close(window, cx)));
        let panel = self.panel(window, cx);
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(deferred(
                anchored().position(point(px(0.), px(0.))).child(rest),
            ))
            .child(
                deferred(
                    anchored()
                        .anchor(Anchor::BottomLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(panel),
                )
                .with_priority(1),
            )
    }
}
