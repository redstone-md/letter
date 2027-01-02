use gpui::{AnyElement, AnyView, App, Context, Div, Entity, Window, div, prelude::*, px};
use rust_i18n::t;

use super::{
    ShowSettings, Synchronize,
    doing_panel::{DoingPanel, PanelClosed},
    doing_words::words_of,
    sidebar::Sidebar,
};
use crate::{
    accounts::{summary, summary_parts},
    session::{
        Page, Session,
        doing::{Kind, Work, headline},
    },
    shared::{
        keys::shortcut,
        palette::Palette,
        patience::{Patience, Sign},
        ui::{
            IconButton, IconName, ProgressBar, TOOLTIP_DELAY, Tooltip, TypeScale, dp, inner_ring,
        },
    },
};

/// The foot of the desk.
#[derive(Default)]
pub(super) struct Foot {
    patience: Patience,
    /// What it speaks of, also for the moment that a sign stays.
    shown: Option<Work>,
    panel: Option<Entity<DoingPanel>>,
}

impl Foot {
    fn spoken(&self) -> Option<Kind> {
        self.shown.as_ref().map(|work| work.kind)
    }
}

/// What stands there.
struct Status {
    first: String,
    second: Option<String>,
    /// Both of them, for a tooltip and a screen reader.
    whole: String,
}

impl Status {
    fn of(session: &Session, work: Option<&Work>) -> Self {
        if let Some(work) = work {
            let said = words_of(session, work);
            return Self {
                whole: said.whole(),
                first: said.what,
                second: said.more,
            };
        }
        let (count, age) = summary_parts(session);
        Self {
            first: if age.is_some() {
                format!("{count},")
            } else {
                count
            },
            second: age,
            whole: summary(session),
        }
    }

    /// As it is now, also while somebody reads it.
    fn tooltip(
        session: &Entity<Session>,
        spoken: Option<Kind>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + use<> + 'static {
        Tooltip::following(session, move |session| {
            Self::of(session, headline(session, spoken).as_ref()).whole
        })
    }
}

impl Sidebar {
    /// The work that is worth a word. A check that is over at once is none.
    fn work_shown(&mut self, cx: &mut Context<Self>) -> Option<Work> {
        let spoken = self.foot.spoken();
        let work = headline(self.session.read(cx), spoken);
        let sign = self.foot.patience.sign(work.is_some(), cx);
        if sign == Sign::None {
            self.foot.shown = None;
        } else if work.is_some() {
            self.foot.shown = work;
        } else if let Some(check) = &mut self.foot.shown
            && check.kind == Kind::Check
        {
            check.done = check.total;
        }
        self.foot.shown.clone()
    }

    fn open_doing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = DoingPanel::open(&self.session, window, cx);
        cx.subscribe(&panel, |this, _, _: &PanelClosed, cx| {
            this.foot.panel = None;
            cx.notify();
        })
        .detach();
        self.foot.panel = Some(panel);
        cx.notify();
    }

    /// The last line of the desk: what Letter is doing, and otherwise how far
    /// the mailboxes can be trusted. "Nothing new" means something only if they
    /// were read.
    pub(super) fn status_line(&mut self, is_rail: bool, cx: &mut Context<Self>) -> Div {
        let work = self.work_shown(cx);
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let status = Status::of(session, work.as_ref());
        let is_checking = work
            .as_ref()
            .is_some_and(|work| work.kind == Kind::Check && work.is_going());
        // It lies over the line, which keeps its room.
        let bar = work
            .as_ref()
            .filter(|work| work.total > 0 && work.is_going());
        let bar = bar.map(|work| {
            let id = gpui::SharedString::from(format!("foot {:?}", work.kind));
            let bar = ProgressBar::new(id, status.first.clone(), work.done, work.total);
            div()
                .absolute()
                .top(px(-1.))
                .left_0()
                .w_full()
                .child(bar.edge().on_desk())
        });
        let line = div()
            .relative()
            .flex_none()
            .pt(dp(8.))
            .flex()
            .items_center()
            .border_t_1()
            .border_color(palette.desk_line)
            .children(bar);
        let buttons = Self::foot_buttons(is_rail, session.page == Page::Settings, is_checking);
        if is_rail {
            let sign = self.rail_sign(work.is_some(), status.whole, cx);
            let column = div().flex().flex_col().gap(dp(4.));
            return line
                .justify_center()
                .children(self.foot.panel.clone())
                .child(column.child(sign).child(buttons));
        }
        line.children(self.foot.panel.clone())
            .child(self.status_words(status, cx))
            .child(buttons)
    }

    fn foot_buttons(is_rail: bool, is_at_settings: bool, is_checking: bool) -> Div {
        let check = IconButton::new("synchronize", IconName::Refresh, t!("rail.sync"))
            .key(shortcut("R"))
            .on_desk()
            .working(is_checking)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Synchronize), cx));
        let settings = IconButton::new("settings", IconName::Settings, t!("rail.settings"))
            .key(shortcut(","))
            .on_desk()
            .active(is_at_settings)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowSettings), cx));
        let named = |name: &'static str| div().debug_selector(move || name.into());
        div()
            .flex()
            .flex_none()
            .when(is_rail, |this| this.flex_col().gap(dp(4.)))
            .child(named("synchronize").child(check))
            .child(named("settings").child(settings))
    }

    /// The same words as a sign, always there, so that the buttons below it
    /// never move.
    fn rail_sign(&self, is_working: bool, words: String, cx: &Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let health = session.health.summary();
        // A server that did not answer for a moment is asked again by itself.
        let is_behind = session.health.inboxes_read(session.health_time()) < health.total;
        let mut lost = health.not_read.iter();
        let symbol = if lost.any(|id| !session.is_asked_anew(id)) {
            IconName::Warning
        } else if is_working || is_behind {
            IconName::Postmark
        } else {
            IconName::Check
        };
        let button = IconButton::new("status", symbol, words)
            .on_desk()
            // The panel says more, and a tooltip would lie over it.
            .tooltip(
                self.foot
                    .panel
                    .is_none()
                    .then(|| Status::tooltip(&self.session, self.foot.spoken())),
            )
            .on_click(cx.listener(|this, _, window, cx| this.open_doing(window, cx)));
        div()
            .debug_selector(|| "status".into())
            .child(button)
            .into_any_element()
    }

    fn status_words(&self, status: Status, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        div()
            .id("status")
            .debug_selector(|| "status".into())
            .role(gpui::Role::Button)
            .aria_label(status.whole.clone())
            .when(self.foot.panel.is_none(), |words| {
                words
                    .tooltip_show_delay(TOOLTIP_DELAY)
                    .tooltip(Status::tooltip(&self.session, self.foot.spoken()))
            })
            .flex_1()
            .min_w_0()
            // Three lines of a note, also while fewer are needed.
            .h(dp(50.))
            .pl(dp(10.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .type_note()
            .text_color(palette.desk_muted)
            .hover(|style| style.text_color(palette.desk_text))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_click(cx.listener(|this, _, window, cx| this.open_doing(window, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .child(div().line_clamp(2).child(status.first))
                    .children(status.second.map(|second| div().truncate().child(second))),
            )
            .into_any_element()
    }
}
