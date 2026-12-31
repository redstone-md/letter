use gpui::{App, ClickEvent, Entity, Window, div, prelude::*};
use letter_accounts::{Account, MailProvider};

use super::{
    account_stamp,
    health_words::{detail_words, remedy, sign_in_again, state_words},
    space_words::space_words,
};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        phrase::colon,
        ui::{IconName, TypeScale, dp, icon, inner_ring},
    },
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One mailbox: when it was read, how much of it is here, and what to do if it
/// is not read.
#[derive(IntoElement)]
pub struct HealthRow {
    pub session: Entity<Session>,
    pub account: Account,
    pub is_open: bool,
    pub on_click: ClickHandler,
}

impl RenderOnce for HealthRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let mailbox = session.health.mailbox(&self.account.id);
        let is_lost = !session.health.is_read(&self.account.id);
        let state = mailbox.map(state_words).unwrap_or_default();
        let details = detail_words(session, &self.account.id);
        let space = space_words(session, &self.account.id);
        let provider = MailProvider::of_address(&self.account.address)
            .map_or_else(|| self.account.imap.host.clone(), |it| it.name.to_owned());
        let repair = mailbox
            .filter(|_| is_lost)
            .map(|mailbox| remedy(&self.session, &self.account, &mailbox.state));
        let cannot_send = session
            .cannot_send
            .get(&self.account.id)
            .map(|it| it.short.clone());
        let repair = repair.or_else(|| {
            cannot_send.as_ref()?;
            Some(sign_in_again(&self.session, &self.account))
        });
        let facts = [
            Some(&state),
            Some(&details),
            space.as_ref().map(|it| &it.0),
            cannot_send.as_ref(),
        ];
        let facts: Vec<_> = facts.into_iter().flatten().map(String::as_str).collect();
        let facts = facts.join(". ");
        let chevron = if self.is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        div()
            .id(gpui::SharedString::from(self.account.address.clone()))
            .role(gpui::Role::Button)
            .aria_label(colon(&self.account.address, facts))
            .aria_expanded(self.is_open)
            .min_h(dp(44.))
            .px(dp(24.))
            .py(dp(6.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .border_b_1()
            .border_color(palette.border)
            .when(is_lost, |this| this.bg(palette.signal_background))
            .hover(|style| style.bg(palette.hover))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(self.on_click)
            .child(icon(chevron, dp(12.), palette.muted))
            .children(account_stamp(session, &self.account.id, 22.))
            .child(
                div()
                    .w(dp(250.))
                    .flex_none()
                    .child(div().truncate().child(self.account.address.clone()))
                    .child(
                        div()
                            .truncate()
                            .type_note()
                            .text_color(palette.muted)
                            .child(provider),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .when(is_lost, |this| this.text_color(palette.signal))
                            .child(state),
                    )
                    .child(div().type_note().text_color(palette.muted).child(details))
                    .children(
                        cannot_send
                            .map(|words| div().type_note().text_color(palette.signal).child(words)),
                    )
                    .children(space.map(|(words, is_urgent)| {
                        let color = if is_urgent {
                            palette.signal
                        } else {
                            palette.muted
                        };
                        div().type_note().text_color(color).child(words)
                    })),
            )
            .children(repair)
    }
}
