//! What else the sender of a group wrote, so that nobody takes the group for
//! all of it.

use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*};
use letter_mail::MessageId;
use rust_i18n::t;

use super::page::GroupsPage;
use crate::{
    app::groups::NoticeGroup,
    attention::TextLink,
    session::Session,
    shared::{palette::Palette, ui::dp},
};

/// Links that find room in one line.
const MOST: usize = 2;

impl GroupsPage {
    /// Mail of the same sender that waits for the user or is not clear.
    pub(super) fn others(&self, group: &NoticeGroup, cx: &Context<Self>) -> Div {
        let found = others(self.session.read(cx), group);
        let is_none = found.is_empty();
        let links = found.into_iter().take(MOST).map(|(id, title)| {
            let link = TextLink::new(
                SharedString::from(format!("other {}", id.0)),
                title,
                cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.open_message(id, cx));
                }),
            );
            div().min_w_0().overflow_hidden().child(link)
        });
        div()
            .px(dp(24.))
            .pt(dp(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(16.))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("groups.not_here").into_owned()),
            )
            .children(links)
            .when(is_none, |row| {
                row.child(
                    div()
                        .text_color(Palette::of(cx).muted)
                        .child(t!("groups.nothing_else").into_owned()),
                )
            })
    }
}

fn others(session: &Session, group: &NoticeGroup) -> Vec<(MessageId, String)> {
    let board = &session.attention.board;
    let cases = board.needs_me.iter();
    // An outage that lasts too long is a case, and still of this group.
    let is_own = |id: &MessageId| group.voices.contains(id);
    let cases = cases.filter(|case| case.party == group.party && !case.messages.iter().any(is_own));
    let cases = cases.filter_map(|case| Some((*case.messages.last()?, case.title.clone())));
    let unclear = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
    let unclear = unclear
        .filter(|row| row.address.eq_ignore_ascii_case(&group.address))
        .filter(|row| !group.mails.contains(&row.key))
        .map(|row| (row.id, row.subject.clone()));
    cases.chain(unclear).collect()
}
