//! Lines of the list that are no message of a server.

use gpui::{Context, Div, FontWeight, div, prelude::*};
use letter_mail::{Address, FolderRole, MailScope, StoredDraft};
use rust_i18n::t;

use super::{ListPane, list_entries::Entry, row_style::RowStyle};
use crate::{
    attention::TextLink,
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::grouped,
        ui::{IconButton, IconName, TypeScale, dp, icon, inner_ring},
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

    /// A draft of this computer. A click goes on with it.
    pub(super) fn draft_row(
        &self,
        index: usize,
        draft: StoredDraft,
        style: RowStyle,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let content = &draft.draft;
        let or = |text: &str, key: &str| match text.trim() {
            "" => t!(key).into_owned(),
            text => text.to_owned(),
        };
        let people = Address::parse_list(&content.to);
        let people: Vec<_> = people.iter().map(Address::display_name).collect();
        let to = or(&people.join(", "), "compose.no_recipient");
        let subject = or(&content.subject, "mail.no_subject");
        let body = content.body.split_whitespace();
        let body: Vec<_> = body.take(40).collect();
        let time = DateLabel::new(draft.changed_at).short();
        let label = format!("{to}, {subject}, {}", t!("compose.only_here"));
        let deleted = draft.clone();
        let what = div()
            .flex_1()
            .min_w_0()
            .when(style.is_wide, |this| {
                this.flex().items_center().gap(dp(12.))
            })
            .child(
                div()
                    .truncate()
                    .when(style.is_wide, |this| this.w(dp(200.)).flex_none())
                    .child(to),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap(dp(8.))
                    .child(div().flex_none().max_w_full().truncate().child(subject))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(palette.muted)
                            .child(body.join(" ")),
                    ),
            );
        div()
            .id(("draft", index))
            .role(gpui::Role::Button)
            .aria_label(label)
            .w_full()
            .h(dp(style.height()))
            .pl(dp(if style.is_wide { 24. } else { 16. }))
            .pr(dp(12.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(|this| this.shadow(inner_ring(palette.accent)))
            .hover(|this| this.bg(palette.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.session.update(cx, |session, cx| {
                    session.compose(Some(draft.clone()), cx);
                });
            }))
            .child(icon(IconName::Draft, dp(16.), palette.ink))
            .child(what)
            .child(
                div()
                    .flex_none()
                    .type_note()
                    .text_color(palette.muted)
                    .child(t!("compose.only_here").into_owned()),
            )
            .child(
                div()
                    .flex_none()
                    .type_note()
                    .text_color(palette.muted)
                    .child(time),
            )
            .child(
                IconButton::new(("drop-draft", index), IconName::Trash, t!("compose.delete"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.session.update(cx, |session, cx| {
                            session.delete_draft(deleted.clone(), cx);
                        });
                    })),
            )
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
    let is_here =
        (is_inbox || session.is_unread_only()) && mail.query.is_empty() && !session.is_messenger();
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
