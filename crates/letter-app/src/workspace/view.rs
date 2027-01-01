use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{Context, Entity, FocusHandle, FontFeatures, Pixels, Window, div, prelude::*, px};

use super::{
    area_views::AreaViews,
    key_guard::KeyGuard,
    sidebar::Sidebar,
    toast::Toast,
    waiting_lines::WaitingLines,
    window_frame::{resize_grips, sheet_corners},
};
use crate::{
    accounts::{AccountForm, HealthPage},
    attention::{DayShelf, FirstLookPage, LaterPage, NowPage, Sheets, UnclearPage},
    bulk::progress_line,
    mail::{Composer, ListPane, Reader},
    messenger::ChatView,
    session::{Page, Session},
    settings::SettingsPage,
    shared::{
        assets::FONT_FAMILY,
        motion::{Entrance, Presence},
        palette::Palette,
        ui::{TypeScale, dp},
        web_page::Unopened,
    },
    updates::update_line,
    welcome::Welcome,
};

/// From this width on a mail can stand beside its list.
const ROOMY: Pixels = px(1100.);

pub(super) const SHEET_RADIUS: Pixels = px(10.);

pub const KEY_CONTEXT: &str = "Workspace";
const WITH_TOUR: &str = "Workspace Tour";

pub struct Workspace {
    pub(super) session: Entity<Session>,
    pub(crate) focus: FocusHandle,
    pub(super) sidebar: Entity<Sidebar>,
    pub(super) now: Entity<NowPage>,
    pub(super) shelf: Entity<DayShelf>,
    pub(super) first_look: Entity<FirstLookPage>,
    pub(super) unclear: Entity<UnclearPage>,
    pub(super) later: Entity<LaterPage>,
    pub(super) sheets: Entity<Sheets>,
    pub(super) list: Entity<ListPane>,
    pub(crate) reader: Entity<Reader>,
    pub(super) chat: Entity<ChatView>,
    pub(super) composer: Entity<Composer>,
    pub(super) accounts: Entity<AccountForm>,
    pub(super) mailboxes: Entity<HealthPage>,
    pub(super) settings: Entity<SettingsPage>,
    pub(super) welcome: Entity<Welcome>,
    pub(super) toast: Entity<Toast>,
    pub(super) composing: Presence,
    pub(super) entrance: Entrance,
    pub(super) areas: AreaViews,
    guard: Rc<RefCell<KeyGuard>>,
    /// Every letter that did not go out has its line, not only the first ones.
    pub(super) shows_all_stopped: bool,
    pub(super) waiting: WaitingLines,
}

impl Workspace {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |this, session, cx| {
            let is_open = session.read(cx).page == Page::Compose;
            this.composing
                .set(is_open, |workspace: &mut Self| &mut workspace.composing, cx);
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Shortcuts need a focused element, and pages come and go.
        cx.on_focus_lost(window, |this, window, cx| {
            window.focus(&this.home_focus(cx), cx);
        })
        .detach();
        Self::measure(&session, window, cx);
        cx.observe_window_bounds(window, |this, window, cx| {
            Self::measure(&this.session, window, cx);
        })
        .detach();
        cx.observe_global::<Unopened>(|_, cx| cx.notify()).detach();
        // The choices after G come and go with it.
        cx.observe_pending_input(window, |_, _, cx| cx.notify())
            .detach();
        let list = cx.new(|cx| ListPane::new(session.clone(), cx));
        let accounts = cx.new(|cx| AccountForm::new(session.clone(), cx));
        let welcome = cx.new(|cx| Welcome::new(session.clone(), accounts.clone(), window, cx));
        session.update(cx, |session, cx| {
            session.take_look_of(window.appearance(), cx);
        });
        Self {
            sidebar: cx.new(|cx| Sidebar::new(session.clone(), cx)),
            now: cx.new(|cx| NowPage::new(session.clone(), cx)),
            shelf: cx.new(|cx| DayShelf::new(session.clone(), cx)),
            first_look: cx.new(|cx| FirstLookPage::new(session.clone(), cx)),
            unclear: cx.new(|cx| UnclearPage::new(session.clone(), cx)),
            later: cx.new(|cx| LaterPage::new(session.clone(), cx)),
            sheets: cx.new(|cx| Sheets::new(session.clone(), focus.clone(), window, cx)),
            list,
            reader: cx.new(|cx| Reader::new(session.clone(), cx)),
            chat: cx.new(|cx| ChatView::new(session.clone(), cx)),
            composer: cx.new(|cx| Composer::new(session.clone(), window, cx)),
            accounts,
            welcome,
            mailboxes: cx.new(|cx| HealthPage::new(session.clone(), cx)),
            settings: cx.new(|cx| SettingsPage::new(session.clone(), cx)),
            toast: cx.new(|cx| Toast::new(session.clone(), cx)),
            composing: Presence::default(),
            entrance: Entrance::default(),
            areas: AreaViews::new(&session, &focus, window, cx),
            guard: Self::guard_keys(window, cx),
            shows_all_stopped: false,
            waiting: WaitingLines::default(),
            session,
            focus,
        }
    }

    /// Notes whether the window has room for two things side by side.
    fn measure(session: &Entity<Session>, window: &Window, cx: &mut Context<Self>) {
        let is_cramped = window.viewport_size().width < ROOMY;
        if session.read(cx).is_cramped != is_cramped {
            session.update(cx, |session, cx| {
                session.is_cramped = is_cramped;
                cx.notify();
            });
        }
    }

    pub(crate) fn session(&self) -> &Entity<Session> {
        &self.session
    }

    pub(super) fn update(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Session, &mut Context<Session>),
    ) {
        self.session.update(cx, change);
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let font_size = self.session.read(cx).settings.appearance.font_size;
        // Everything measured in `dp` follows the text size.
        window.set_rem_size(px(font_size / 14. * 16.));
        if self.session.read(cx).welcome.layer.is_some() {
            return self.first_minutes(window, cx);
        }
        let shelf = DayShelf::below_sheet(&self.shelf, window, cx);
        self.waiting.follow(self.session.read(cx));
        let offer = self.waiting.may_offer();
        let offer = offer.then(|| update_line(&self.session, cx)).flatten();
        let guard = self.guard.clone();
        let session = self.session.read(cx);
        // The first look lays its own sheet on the desk.
        let context = if session.tour.stop.is_some() {
            WITH_TOUR
        } else {
            KEY_CONTEXT
        };
        let is_on_desk = session.shows_first_look() && !session.mail.is_reading;
        self.actions(cx)
            .capture_key_up(move |event, _, _| {
                guard.borrow_mut().release(&event.keystroke.key);
            })
            .key_context(context)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .bg(palette.desk_fill())
            .text_color(palette.text)
            .font_family(FONT_FAMILY)
            // Digits of one width, so that numbers stand below each other.
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .type_body()
            .child(self.sidebar.clone())
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.title_bar(window, cx))
                    .child(
                        // A column, so that the shelf can stand under the sheet
                        // and take its height from it.
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .pr(dp(8.))
                            .pb(dp(8.))
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_hidden()
                                    .rounded(SHEET_RADIUS)
                                    .when(!is_on_desk, |sheet| sheet.bg(palette.surface))
                                    .flex()
                                    .flex_col()
                                    .child(div().flex_1().min_h_0().child(self.page(window, cx)))
                                    .children(progress_line(&self.session, cx))
                                    .children(self.outbox_line(cx))
                                    .children(self.presence_line(cx))
                                    .children(offer)
                                    .children(
                                        (!is_on_desk)
                                            .then(|| sheet_corners(SHEET_RADIUS, palette.desk_end)),
                                    )
                                    .children(self.go_panel(window, cx)),
                            )
                            .children(shelf),
                    ),
            )
            .children(self.compose_sheet(window, cx))
            .child(self.sheets.clone())
            .children(self.areas.overlays.clone())
            .children(self.closing_question(cx))
            .children(self.losing_question(cx))
            .children(self.unopened_line(cx))
            .children(resize_grips(window))
            .into_any_element()
    }
}
