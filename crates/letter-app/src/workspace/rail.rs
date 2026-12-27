use gpui::{Context, Entity, Window, div, prelude::*, px};
use letter_mail::FolderRole;
use rust_i18n::t;

use crate::{
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, Stamp, count_badge, icon},
    },
};

/// The narrow column of accounts on the left edge.
pub struct Rail {
    session: Entity<Session>,
}

impl Rail {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

    fn accounts(&self, cx: &mut Context<Self>) -> Vec<gpui::Stateful<gpui::Div>> {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let store = session.services.store.clone();
        let entries: Vec<_> = session
            .accounts
            .iter()
            .map(|account| {
                let unread = store
                    .unread_in(&account.id, FolderRole::Inbox)
                    .unwrap_or_default();
                let selected = session.account_filter.as_ref() == Some(&account.id);
                (
                    account.id.clone(),
                    account.address.clone(),
                    unread,
                    selected,
                )
            })
            .collect();
        entries
            .into_iter()
            .enumerate()
            .map(|(index, (id, address, unread, selected))| {
                div()
                    .id(("account", index))
                    .role(gpui::Role::Button)
                    .aria_label(address.clone())
                    .relative()
                    .p(px(3.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .tab_index(0)
                    .when(selected, |this| this.bg(palette.surface))
                    .hover(|style| style.bg(palette.hover))
                    .focus_visible(|style| style.border_2().border_color(palette.accent))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = Some(id.clone());
                        this.session
                            .update(cx, |session, cx| session.filter_account(id, cx));
                    }))
                    .child(Stamp::new(address, px(40.)))
                    .children(
                        count_badge(unread, cx)
                            .map(|badge| badge.absolute().top(px(-2.)).right(px(-4.))),
                    )
            })
            .collect()
    }
}

impl Render for Rail {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let page = session.page;
        let shows_all = session.account_filter.is_none();
        let is_syncing = !session.syncing.is_empty();
        div()
            .w(px(64.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_3()
            .bg(palette.canvas)
            .child(
                div()
                    .id("all-accounts")
                    .role(gpui::Role::Button)
                    .aria_label(t!("rail.all").into_owned())
                    .size(px(46.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .tab_index(0)
                    .when(shows_all, |this| this.bg(palette.surface))
                    .hover(|style| style.bg(palette.hover))
                    .focus_visible(|style| style.border_2().border_color(palette.accent))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.filter_account(None, cx));
                    }))
                    .child(icon(IconName::Mail, px(22.), palette.text)),
            )
            .children(self.accounts(cx))
            .child(
                IconButton::new("add-account", IconName::Plus, t!("rail.add"))
                    .active(page == Page::AddAccount)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.show(Page::AddAccount, cx));
                    })),
            )
            .child(div().flex_1())
            .child(
                IconButton::new("synchronize", IconName::Refresh, t!("rail.sync"))
                    .active(is_syncing)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.update(cx, Session::synchronize);
                    })),
            )
            .child(
                IconButton::new("settings", IconName::Settings, t!("rail.settings"))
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
    }
}
