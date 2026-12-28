//! Every mailbox as a stamp, with its name and how far it was read.

use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px};
use letter_accounts::Account;
use letter_mail::{AccountState, FailureKind};
use rust_i18n::t;

use super::FirstLookPage;
use crate::{
    accounts::account_stamp,
    session::{Mailbox, Page, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{IconName, Tooltip, TypeScale, dp, icon, inner_ring},
    },
};

const STAMP: f32 = 44.;

impl FirstLookPage {
    pub(super) fn mailboxes(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let stamps = session
            .accounts
            .iter()
            .map(|account| self.mailbox(session, account, cx));
        div()
            .flex_none()
            .pb(dp(8.))
            .flex()
            .flex_wrap()
            .children(stamps)
            .child(self.add(cx))
    }

    fn mailbox(&self, session: &Session, account: &Account, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let state = session.health.mailbox(&account.id);
        let (words, is_lost) = state_words(session, account, state);
        let color = if is_lost {
            palette.desk_signal
        } else {
            palette.desk_muted
        };
        let needs_user = state.is_some_and(
            |it| matches!(it.state, AccountState::NotRead { reason, .. } if reason.needs_user()),
        );
        let known = account.clone();
        cell(
            format!("mailbox {}", account.address),
            format!("{}, {words}", account.address),
            palette,
        )
        .tooltip(Tooltip::of(account.address.clone(), None))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.session.update(cx, |session, cx| {
                if needs_user {
                    session.repair_account(&known, cx);
                } else {
                    session.show(Page::Accounts, cx);
                }
            });
        }))
        .children(account_stamp(session, &account.id, STAMP))
        .child(label(short_address(&account.address)))
        .child(div().max_w_full().truncate().text_color(color).child(words))
    }

    fn add(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let words = t!("first_look.add_hint").into_owned();
        let title = t!("first_look.add").into_owned();
        cell(
            "add-mailbox".to_owned(),
            t!("health.add").into_owned(),
            palette,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.show(Page::AddAccount, cx));
        }))
        .child(
            div()
                .size(dp(STAMP))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .border_1()
                .border_dashed()
                .border_color(palette.desk_muted)
                .child(icon(IconName::Plus, dp(16.), palette.desk_text)),
        )
        .child(label(title))
        .child(div().text_color(palette.desk_muted).child(words))
    }
}

fn cell(id: String, sentence: String, palette: Palette) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .role(gpui::Role::Button)
        .aria_label(sentence)
        .flex_1()
        .min_w(dp(72.))
        .max_w(dp(96.))
        .px(dp(3.))
        .py(dp(4.))
        .flex()
        .flex_col()
        .items_center()
        .rounded(px(7.))
        .type_note()
        .text_color(palette.desk_text)
        .hover(|style| style.bg(palette.desk_hover))
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
}

fn label(name: String) -> Div {
    div()
        .pt(dp(5.))
        .max_w_full()
        .truncate()
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(name)
}

/// `ops@northwind` for ops@northwind.example: enough to tell them apart.
fn short_address(address: &str) -> String {
    let (name, domain) = address.split_once('@').unwrap_or((address, ""));
    match domain.split('.').next().filter(|label| !label.is_empty()) {
        Some(label) => format!("{name}@{label}"),
        None => name.to_owned(),
    }
}

/// What stands under the stamp, and whether the mailbox is not read.
fn state_words(session: &Session, account: &Account, state: Option<&Mailbox>) -> (String, bool) {
    let say = |key: &str| t!(format!("first_look.state.{key}")).into_owned();
    let is_syncing = session.health.syncing.contains(&account.id);
    let Some(mailbox) = state else {
        return (say("waiting"), false);
    };
    let words = match &mailbox.state {
        AccountState::NotRead { reason, .. } => match reason {
            FailureKind::NotSignedIn => return (say("sign_in"), true),
            reason if reason.needs_user() => return (say("refused"), true),
            _ if mailbox.failure().is_some() || mailbox.last_read().is_some() => {
                return (say("not_read"), true);
            }
            _ if is_syncing => say("reading"),
            _ => say("waiting"),
        },
        AccountState::Waiting { until, .. } => {
            let time = DateLabel::new(*until).time();
            t!("first_look.state.retry", time = time).into_owned()
        }
        AccountState::CatchingUp { .. } if mailbox.paused_until.is_some() => say("paused"),
        AccountState::CatchingUp { read, total } if *total > 0 => {
            // Not 100 while something is missing.
            let percent = (read * 100 / total).min(99);
            t!("first_look.state.reading_part", percent = percent).into_owned()
        }
        AccountState::CatchingUp { .. } => say("reading"),
        AccountState::Current => say("read"),
    };
    (words, false)
}

#[cfg(test)]
mod tests {
    use super::short_address;

    #[test]
    fn a_short_address_still_tells_the_mailbox() {
        assert_eq!(short_address("ops@northwind.example"), "ops@northwind");
        assert_eq!(short_address("nobody"), "nobody");
    }
}
