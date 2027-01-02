use gpui::{App, ClickEvent, Entity, Window, div, prelude::*};
use letter_accounts::{Account, MailProvider};
use rust_i18n::t;

use super::{
    account_stamp,
    health_words::{detail_words, state_words},
    remedy::Remedy,
    space_words::space_words,
};
use crate::{
    session::{Session, doing::reading_old},
    shared::{
        palette::Palette,
        phrase::colon,
        ui::{IconName, ProgressBar, TOOLTIP_DELAY, Tooltip, TypeScale, dp, icon, inner_ring},
    },
};

const ROW: f32 = 52.;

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
            .map(|mailbox| Remedy::of(&self.session, &self.account, &mailbox.state).button());
        let older = reading_old(session, &self.account.id).filter(|work| work.total > 0);
        let older = older.map(|work| {
            let id = gpui::SharedString::from(format!("older {}", self.account.id.as_str()));
            let words = t!("status.reading_old");
            ProgressBar::new(id, words, work.done, work.total).width(dp(120.))
        });
        let cannot_send = session
            .cannot_send
            .get(&self.account.id)
            .map(|it| it.short.clone());
        let repair = repair.or_else(|| {
            cannot_send.as_ref()?;
            Some(Remedy::sign_in_again(&self.session, &self.account).button())
        });
        let facts = [
            Some(&state),
            Some(&details),
            space.as_ref().map(|it| &it.0),
            cannot_send.as_ref(),
        ];
        let facts: Vec<_> = facts.into_iter().flatten().map(String::as_str).collect();
        let facts = facts.join(". ");
        // Two lines for every mailbox, whatever happens to it: the rows below
        // must not move. The whole of it is in the tooltip.
        let whole = facts.clone();
        let note = cannot_send
            .map(|words| (words, true))
            .or_else(|| space.clone().filter(|(_, is_urgent)| *is_urgent))
            .unwrap_or_else(|| {
                let space = space.map(|(words, _)| words);
                let parts = [Some(details), space].into_iter().flatten();
                let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
                (parts.join(" · "), false)
            });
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
            .h(dp(ROW))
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
                    .id("state")
                    .flex_1()
                    .min_w_0()
                    .tooltip_show_delay(TOOLTIP_DELAY)
                    .tooltip(Tooltip::of(whole, None))
                    .child(
                        div()
                            .truncate()
                            .when(is_lost, |this| this.text_color(palette.signal))
                            .child(state),
                    )
                    .child(
                        div()
                            .truncate()
                            .type_note()
                            .min_h(dp(16.))
                            .text_color(if note.1 {
                                palette.signal
                            } else {
                                palette.muted
                            })
                            .child(note.0),
                    ),
            )
            .children(older)
            .children(repair)
    }
}
