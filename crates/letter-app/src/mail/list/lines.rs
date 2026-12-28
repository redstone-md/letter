//! Lines of the list that are no message of a server.

use gpui::{Context, Div, FontWeight, div, prelude::*};
use letter_mail::{FolderRole, MailScope};
use rust_i18n::t;

use super::{ListPane, entries::Entry, row::RowStyle};
use crate::{
    attention::TextLink,
    session::Session,
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{TypeScale, dp},
    },
};

impl ListPane {
    pub(super) fn older(&self, count: u64, style: RowStyle, cx: &Context<Self>) -> Div {
        let open = cx.listener(|this, _, _, cx| {
            this.session.update(cx, |session, cx| {
                session.open_older_unread(session.mail.account_filter.clone(), cx);
            });
        });
        let words = t!("first_look.older_line", count = grouped(count));
        div()
            .w_full()
            .h(dp(style.height()))
            .pl(dp(24.))
            .pr(dp(24.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .text_color(Palette::of(cx).muted)
            .child(div().truncate().child(words.into_owned()))
            .child(TextLink::new("open-older", t!("act.open"), open))
    }
}

/// The end of the inbox leads to unread mail that does not count any more.
pub(super) fn older_line(session: &Session) -> Option<Entry> {
    let mail = &session.mail;
    let is_inbox = matches!(
        mail.scope,
        MailScope::Role {
            role: FolderRole::Inbox,
            ..
        }
    );
    let is_here = is_inbox && mail.query.is_empty() && !session.is_messenger();
    let count = session.older_unread(mail.account_filter.as_ref());
    (is_here && count > 0).then_some(Entry::Older(count))
}

pub(super) fn day_line(day: &str, style: RowStyle, cx: &Context<ListPane>) -> Div {
    div()
        .w_full()
        .h(dp(style.height()))
        .pl(dp(24.))
        .pb(dp(4.))
        .flex()
        .items_end()
        .border_b_1()
        .border_color(Palette::of(cx).border)
        .type_note()
        .font_weight(FontWeight::MEDIUM)
        .text_color(Palette::of(cx).ink)
        .child(day.to_owned())
}
