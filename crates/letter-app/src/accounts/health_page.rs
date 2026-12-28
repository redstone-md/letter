use gpui::{Context, Entity, Window, div, prelude::*};
use letter_accounts::AccountId;
use rust_i18n::t;

use super::{details::Details, health_row::HealthRow};
use crate::{
    session::{Page, Session},
    shared::ui::{Button, IconName, TypeScale, dp, page_head},
};

/// Every mailbox with its state, and what can be chosen for it.
pub struct HealthPage {
    session: Entity<Session>,
    /// The account whose choices are open. One at a time.
    open: Option<Entity<Details>>,
}

impl HealthPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            open: None,
        }
    }

    fn toggle(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        let was_open = self
            .open
            .take()
            .is_some_and(|open| open.read(cx).account == *id);
        if !was_open {
            let (session, id) = (self.session.clone(), id.clone());
            self.open = Some(cx.new(|cx| Details::new(session, id, cx)));
        }
        cx.notify();
    }
}

impl Render for HealthPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let rows: Vec<_> = session
            .accounts
            .iter()
            .map(|account| {
                let id = account.id.clone();
                let details = self
                    .open
                    .as_ref()
                    .filter(|open| open.read(cx).account == id);
                div()
                    .child(HealthRow {
                        session: self.session.clone(),
                        account: account.clone(),
                        is_open: details.is_some(),
                        on_click: Box::new(cx.listener(move |this, _, _, cx| {
                            this.toggle(&id, cx);
                        })),
                    })
                    .children(details.cloned())
            })
            .collect();
        let add = Button::new("connect-mailbox", t!("health.add"))
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.show(Page::AddAccount, cx));
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(page_head(t!("view.accounts").into_owned(), cx).child(add))
            .child(
                div()
                    .id("mailboxes")
                    .flex_1()
                    .min_h_0()
                    .pb(dp(24.))
                    .overflow_y_scroll()
                    .children(rows),
            )
    }
}
