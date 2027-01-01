use std::{borrow::Cow, collections::HashMap};

use gpui::{
    AnimationExt, Context, Div, Entity, SharedString, Stateful, Window, div, prelude::*, px, white,
};
use letter_accounts::AccountId;
use letter_settings::MailMode;
use rust_i18n::t;

use super::{
    Compose, ToggleSidebar,
    nav_row::{NavRow, RowKind, Trailing},
    status_line::Foot,
    title_bar::TITLE_BAR,
    window_frame::{LEADING_SPACE, draggable},
};
use crate::{
    command::OpenCommand,
    journal::JOURNAL,
    mail::groups::GROUPS,
    session::{Page, Session},
    shared::{
        keys::shortcut,
        motion::quick,
        palette::Palette,
        ui::{IconButton, IconName, Tooltip, TypeScale, dp, focus_ring, icon, inner_ring, logo},
    },
    welcome::tour::{Target, marked, target},
};

const WIDTH: f32 = 240.;
/// Icons and stamps only.
const RAIL: f32 = 56.;

/// The desk at the left: search, the three views, the accounts, and how far
/// they can be trusted.
pub struct Sidebar {
    pub(super) session: Entity<Session>,
    /// Groups the user opened or closed; `None` is all accounts together.
    folds: HashMap<Option<AccountId>, bool>,
    pub(super) foot: Foot,
}

/// How wide the desk stands beside the sheet.
pub fn sidebar_width(session: &Session) -> f32 {
    if session.has_rail() { RAIL } else { WIDTH }
}

impl Sidebar {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            folds: HashMap::new(),
            foot: Foot::default(),
        }
    }

    /// All accounts are open from the start, or the only one there is.
    pub(super) fn is_unfolded(&self, account: Option<&AccountId>, session: &Session) -> bool {
        self.folds
            .get(&account.cloned())
            .copied()
            .unwrap_or(account.is_none() || session.accounts.len() == 1)
    }

    pub(super) fn fold(
        &mut self,
        account: Option<AccountId>,
        is_open: bool,
        cx: &mut Context<Self>,
    ) {
        self.folds.insert(account, is_open);
        cx.notify();
    }

    fn fold_button(label: Cow<'static, str>) -> Div {
        let button = IconButton::new("fold-sidebar", IconName::Panel, label)
            .key(shortcut("B"))
            .on_desk()
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx));
        div().debug_selector(|| "fold-sidebar".into()).child(button)
    }

    fn brand(is_rail: bool, cx: &Context<Self>) -> Div {
        let row = draggable(div())
            .h(dp(TITLE_BAR))
            .flex()
            .flex_none()
            .items_center();
        if is_rail {
            // macOS keeps its three buttons there.
            let is_free = !cfg!(target_os = "macos");
            return row.justify_center().children(is_free.then(|| logo(cx)));
        }
        row.gap(dp(10.))
            .pl(px(LEADING_SPACE))
            .pr(dp(4.))
            .child(logo(cx))
            .child(
                div()
                    .flex_1()
                    .type_body()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Letter"),
            )
            // The strip below moves the window.
            .child(Self::fold_button(t!("sidebar.fold")).occlude())
    }

    /// Opens the command field.
    fn search_button(cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let label = SharedString::from(t!("command.field").into_owned());
        div()
            .id("search")
            .role(gpui::Role::Button)
            .aria_label(label)
            .flex_1()
            .min_w_0()
            .h(dp(32.))
            .px(dp(10.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .bg(palette.desk_text.opacity(0.08))
            .hover(|style| style.bg(palette.desk_text.opacity(0.125)))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenCommand), cx))
            .child(icon(IconName::Search, dp(16.), palette.desk_muted))
            .text_color(palette.desk_muted)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(t!("command.search").into_owned()),
            )
            .child(div().flex_none().type_note().child(shortcut("K")))
            .relative()
            .children(target(Target::Search, cx))
    }

    fn compose_button(cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let label = SharedString::from(t!("action.compose").into_owned());
        div()
            .id("compose")
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .w(dp(36.))
            .h(dp(32.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .bg(palette.compose)
            .hover(|style| style.bg(palette.compose_hover))
            .tab_index(0)
            .focus_visible(|style| style.shadow(focus_ring(palette.desk_focus, palette.desk)))
            .tooltip(Tooltip::of(label, Some(shortcut("N").into())))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Compose), cx))
            .child(icon(IconName::Compose, dp(16.), white()))
    }

    /// The three views, with a mark that glides to the current one.
    fn views(&self, is_rail: bool, window: &Window, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        // It is opened from Now and leads back there.
        let is_below_now = matches!(session.page, Page::Area(JOURNAL));
        // Repeated mail is Mail put together.
        let is_grouped = session.page == Page::Area(GROUPS);
        let current =
            (session.shows_mail() || session.shows_attention() || is_below_now || is_grouped).then(
                || {
                    if session.shows_attention() || session.is_at_place() || is_below_now {
                        0
                    } else if session.is_messenger() && !is_grouped {
                        2
                    } else {
                        1
                    }
                },
            );
        let waiting = session.waiting_cases().unwrap_or_default();
        let row = |index: usize, symbol, label: String| {
            NavRow::new(
                ("view", index),
                RowKind::View,
                symbol,
                label,
                cx.listener(move |this, _, _, cx| {
                    this.session.update(cx, |session, cx| match index {
                        0 => session.go_to(Page::Now, cx),
                        1 => session.set_mode(MailMode::Mail, cx),
                        _ => session.set_mode(MailMode::Messenger, cx),
                    });
                }),
            )
            .key(shortcut(&(index + 1).to_string()))
            .current(current == Some(index))
            .rail(is_rail)
        };
        let now = row(0, IconName::Inbox, t!("view.now").into_owned()).trailing(if waiting > 0 {
            Trailing::Waiting(waiting)
        } else {
            Trailing::Nothing
        });
        let mark = current.map(|index| {
            let height = f32::from(dp(RowKind::View.height()).to_pixels(window.rem_size()));
            div()
                .absolute()
                .left_0()
                .w_full()
                .h(px(height))
                .rounded(px(7.))
                .bg(Palette::of(cx).desk_selected)
                .with_spring(
                    "mark",
                    quick(px(index as f32 * height), window),
                    |mark, top| mark.top(top),
                )
        });
        div()
            .relative()
            .flex_none()
            .children(mark)
            .child(now)
            .child(row(1, IconName::Mail, t!("view.mail").into_owned()))
            .child(row(
                2,
                IconName::Messages,
                t!("view.messenger").into_owned(),
            ))
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.status_line(self.session.read(cx).has_rail(), cx);
        let session = self.session.read(cx);
        let is_rail = session.has_rail();
        // A window without room for more would ignore it.
        let unfold =
            (is_rail && !session.is_cramped).then(|| Self::fold_button(t!("sidebar.unfold")));
        let finder = div()
            .flex()
            .flex_none()
            .gap(dp(6.))
            .mt(dp(4.))
            .mb(dp(12.))
            .when(is_rail, |this| {
                let open = IconButton::new("search", IconName::Search, t!("command.field"))
                    .key(shortcut("K"))
                    .on_desk()
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenCommand), cx));
                this.flex_col()
                    .items_center()
                    .children(unfold)
                    .child(marked(Target::Search, open, cx))
            })
            .when(!is_rail, |this| this.child(Self::search_button(cx)))
            .child(Self::compose_button(cx));
        div()
            .w(dp(sidebar_width(session)))
            .h_full()
            .px(dp(8.))
            .pb(dp(8.))
            .flex()
            .flex_none()
            .flex_col()
            .text_color(Palette::of(cx).desk_text)
            .child(Self::brand(is_rail, cx).mx(dp(-4.)))
            .child(finder)
            .child(self.views(is_rail, window, cx))
            .child(self.accounts_head(is_rail, cx))
            .child(
                div()
                    .id("folders")
                    .flex_1()
                    .min_h_0()
                    .pb(dp(8.))
                    .overflow_y_scroll()
                    .children(self.tree(is_rail, cx)),
            )
            .child(status)
    }
}
