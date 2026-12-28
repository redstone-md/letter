//! Everything else that is unread, and what the user decides about it.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::{super::links::TextLink, FirstLookPage};
use crate::{
    session::{FirstLook, Session},
    shared::{
        figures::{FirstLookStack, StackGroup},
        palette::Palette,
        plural::{grouped, plural},
        ui::{Button, TypeScale, dp},
    },
};

/// Mailboxes with a part of their own in the figure.
const GROUPS: usize = 5;

/// Unread mail here and, while history is read, still on the servers.
pub fn unread(session: &Session) -> u64 {
    let pile = &session.attention.board.unread;
    let recent = |account| {
        let of = |counts: &std::collections::HashMap<_, u64>| {
            counts.get(account).copied().unwrap_or_default()
        };
        of(&pile.total).saturating_sub(of(&pile.older))
    };
    let accounts = session.accounts.iter().map(|account| &account.id);
    accounts.map(|id| session.old_mail(id) + recent(id)).sum()
}

fn rest_by_mailbox(session: &Session) -> Vec<StackGroup> {
    let mut groups: Vec<_> = session
        .accounts
        .iter()
        .map(|account| StackGroup {
            label: account.address.clone().into(),
            count: session.old_mail(&account.id),
        })
        .filter(|group| group.count > 0)
        .collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.count));
    if groups.len() > GROUPS + 1 {
        let others = groups.split_off(GROUPS);
        groups.push(StackGroup {
            label: plural("status.of_mailboxes", others.len() as u64).into(),
            count: others.iter().map(|group| group.count).sum(),
        });
    }
    groups
}

impl FirstLookPage {
    pub(super) fn rest(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let is_started = session.first_look() == Some(FirstLook::Started);
        let groups = rest_by_mailbox(session);
        let rest: u64 = groups.iter().map(|group| group.count).sum();
        let found = session.attention.board.needs_me.len() as u64;
        let area = div()
            .flex_1()
            .min_h(dp(120.))
            .px(dp(24.))
            .pt(dp(8.))
            .flex()
            .flex_col()
            .overflow_hidden();
        if rest == 0 {
            let words = t!("first_look.no_rest").into_owned();
            return area
                .type_heading()
                .text_color(palette.desk_text)
                .child(words);
        }
        let (title, words) = if is_started {
            let title = t!("first_look.before", count = grouped(rest)).into_owned();
            (title, t!("first_look.before_hint").into_owned())
        } else {
            let mut words = plural("first_look.rest", rest);
            if found > 0 {
                words = format!("{words}, {}", plural("first_look.marked", found));
            }
            (grouped(rest), words)
        };
        let session = self.session.clone();
        let open = is_started.then(|| {
            div().text_color(palette.desk_text).child(
                TextLink::new("open-older", t!("act.open"), move |_, _, cx| {
                    session.update(cx, |session, cx| session.open_older_unread(None, cx));
                })
                .on_desk(),
            )
        });
        area.child(
            div()
                .flex()
                .flex_none()
                .items_baseline()
                .gap(dp(10.))
                .text_color(palette.desk_muted)
                .child(
                    div()
                        .flex_none()
                        .type_title()
                        .text_color(palette.desk_text)
                        .child(title),
                )
                .child(div().min_w_0().truncate().child(words))
                .children(open),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(FirstLookStack::new(groups, found).started(is_started)),
        )
    }

    pub(super) fn decision(&self, cx: &Context<Self>) -> Div {
        let act = |change: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(move |this, _, _, cx| this.session.update(cx, change))
        };
        let bar = div()
            .flex_none()
            .px(dp(24.))
            .py(dp(8.))
            .flex()
            .items_center()
            .gap(dp(16.))
            .text_color(Palette::of(cx).desk_text);
        if self.session.read(cx).first_look() == Some(FirstLook::Started) {
            return bar
                .justify_end()
                .child(
                    Button::new("take-back", t!("first_look.take_back"))
                        .large()
                        .on_desk()
                        .on_click(act(Session::count_everything_again)),
                )
                .child(
                    Button::new("to-work", t!("first_look.to_work"))
                        .large()
                        .primary()
                        .on_click(act(Session::leave_first_look)),
                );
        }
        bar.child(
            Button::new("start-today", t!("first_look.start"))
                .large()
                .primary()
                .on_click(act(Session::start_from_today)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(t!("first_look.start_hint").into_owned()),
        )
        .child(
            Button::new("keep-all", t!("first_look.keep"))
                .on_desk()
                .on_click(act(Session::keep_everything)),
        )
    }
}
