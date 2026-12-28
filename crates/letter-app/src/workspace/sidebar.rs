use std::collections::HashSet;

use gpui::{AnimationExt, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_mail::FolderRole;
use rust_i18n::t;

use super::{Compose, ToggleSidebar, nav_row::ROW_HEIGHT, ribbon::ribbon};
use crate::{
    session::{Page, Session},
    shared::{
        motion::snappy,
        palette::Palette,
        ui::{Hover, IconButton, IconName, icon},
    },
};

const WIDTH: f32 = 252.;
/// Leaves exactly the icons visible.
const NARROW_WIDTH: f32 = 60.;
pub(super) const GAP: f32 = 2.;

/// Folders of all accounts by role, each with the accounts below it.
pub struct Sidebar {
    pub(super) session: Entity<Session>,
    pub(super) unfolded: HashSet<FolderRole>,
}

impl Sidebar {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            unfolded: HashSet::from([FolderRole::Inbox]),
        }
    }

    fn compose_button(window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let id = SharedString::from("compose").into();
        let hover = Hover::new(&id, window, cx);
        hover
            .track(div().id(id))
            .role(gpui::Role::Button)
            .aria_label(t!("action.compose").into_owned())
            .relative()
            .h(px(36.))
            .w_full()
            .pl(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .overflow_hidden()
            .rounded(px(10.))
            .bg(palette.accent)
            .text_color(palette.on_accent)
            .text_size(px(13.5))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .tab_index(0)
            .active(|style| style.opacity(0.8))
            .focus_visible(|style| style.border_2().border_color(palette.sidebar_text))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Compose), cx))
            .child(hover.fill(palette.on_accent.opacity(0.14), px(10.)))
            .child(icon(IconName::Compose, px(16.), palette.on_accent))
            .child(
                div()
                    .relative()
                    .whitespace_nowrap()
                    .child(t!("action.compose").into_owned()),
            )
    }

    /// One line of buttons, which wraps into a column in the narrow sidebar.
    fn footer(&self, cx: &Context<Self>) -> gpui::Div {
        let session = self.session.read(cx);
        let page = session.page;
        let sync = if session.health.syncing.is_empty() {
            t!("rail.sync")
        } else {
            t!("sidebar.syncing")
        };
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .justify_between()
            .gap(px(GAP))
            .child(
                IconButton::new("synchronize", IconName::Refresh, sync)
                    .on_sidebar()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.update(cx, Session::synchronize);
                    })),
            )
            .child(
                IconButton::new("add-account", IconName::Plus, t!("rail.add"))
                    .on_sidebar()
                    .active(page == Page::AddAccount)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.show(Page::AddAccount, cx));
                    })),
            )
            .child(
                IconButton::new("settings", IconName::Settings, t!("rail.settings"))
                    .on_sidebar()
                    .active(page == Page::Settings)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.update(cx, |session, cx| {
                            if session.page == Page::Settings {
                                session.show_home(cx);
                            } else {
                                session.show(Page::Settings, cx);
                            }
                        });
                    })),
            )
            .child(
                IconButton::new("fold-sidebar", IconName::Panel, t!("sidebar.fold"))
                    .on_sidebar()
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ToggleSidebar), cx);
                    }),
            )
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let is_syncing = !session.health.syncing.is_empty();
        let is_narrow = session.settings.appearance.narrow_sidebar;
        let rows = self.rows(cx);
        let marker = rows.current.map(|top| {
            div()
                .absolute()
                .left_0()
                .w_full()
                .h(px(ROW_HEIGHT))
                .rounded(px(8.))
                .bg(palette.sidebar_selected)
                .with_spring("marker", snappy(px(top)), |marker, top| marker.top(top))
        });
        div()
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .overflow_hidden()
            .bg(palette.sidebar)
            .child(ribbon(is_syncing, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px_3()
                    .pt(px(9.))
                    .pb_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(Self::compose_button(window, cx))
                    .child(
                        div()
                            .id("folders")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .flex_col()
                                    .gap(px(GAP))
                                    .children(marker)
                                    .children(rows.elements),
                            ),
                    )
                    .child(self.footer(cx)),
            )
            .with_spring(
                "width",
                snappy(px(if is_narrow { NARROW_WIDTH } else { WIDTH })),
                |sidebar, width| sidebar.w(width),
            )
    }
}
