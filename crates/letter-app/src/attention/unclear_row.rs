//! A line of Unclear on Now, with the same columns as a case.

use chrono::Utc;
use gpui::{App, Div, Entity, SharedString, Window, div, prelude::*};
use letter_attention::{ReasonValue, ReturnItem};
use rust_i18n::t;

use super::{
    action_bar::Decision,
    group_words::group_words,
    reasons::answered_words,
    row_frame::{Columns, SETTLED, reasons_beside, row_frame},
    statements::{doubt_symbol, in_row, of_unclear},
};
use crate::{
    accounts::account_stamp,
    session::{
        Session,
        attention::RowPointed,
        attention_state::{UnclearEntry, UnclearRow},
    },
    shared::{
        dates::DateLabel,
        due::Due,
        palette::Palette,
        ui::{Edge, Hover, IconName, dp, icon},
    },
};

/// What can be decided about an unclear mail. "Stay visible" and
/// "Quiet" speak of a text that comes again and again, so only notices offer
/// them; their keys always work.
pub fn decisions(row: &UnclearRow) -> impl Iterator<Item = Decision> {
    let is_notice = row.reasons.iter().any(|reason| {
        matches!(
            reason.value,
            ReasonValue::NeverSentBefore | ReasonValue::Undecided { .. }
        )
    });
    [
        Some(Decision::NeedsMe),
        Some(Decision::Clear),
        is_notice.then_some(Decision::StayVisible),
        is_notice.then_some(Decision::Quiet),
        Some(Decision::Spam),
        Some(Decision::Later),
    ]
    .into_iter()
    .flatten()
}

/// One mail, or a group as one line that says how many it holds.
#[derive(IntoElement)]
pub struct UnclearLine {
    session: Entity<Session>,
    /// What the cursor calls the line, whichever of its mails is the first now.
    item: ReturnItem,
    entry: UnclearEntry,
}

/// The line that a page has laid out for this mail.
pub fn unclear_on_screen(session: &Entity<Session>, item: &ReturnItem, cx: &App) -> Div {
    let line = session.read(cx).attention.unclear_on_screen(item);
    let is_over = line.as_ref().is_some_and(|(_, is_over)| *is_over);
    let row = line.map(|(entry, _)| UnclearLine {
        session: session.clone(),
        item: item.clone(),
        entry,
    });
    div()
        .when(is_over, |line| line.opacity(SETTLED))
        .children(row)
}

impl RenderOnce for UnclearLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let Some(row) = self.entry.rows.first().cloned() else {
            return div().into_any_element();
        };
        let item = self.item.clone();
        let session = self.session.read(cx);
        let is_focused = session.attention.cursor.as_ref() == Some(&item);
        let columns = Columns::of(session);
        let stamp = account_stamp(session, &row.account, 22.);
        let group = group_words(&self.entry);
        let is_group = group.is_some();
        let (mark, who, what, why) = match group {
            Some((who, words)) => (IconName::Layers, who, words, vec![row.subject.clone()]),
            None => {
                let answered = Vec::from_iter(row.answered_at.map(answered_words));
                let mut words = in_row(answered, &row.reasons, &row.subject);
                if row.awaits_sent && words.len() < 2 {
                    words.push(t!("reason.sent_unread").into_owned());
                }
                let words = if words.is_empty() || row.is_deleted_elsewhere {
                    let lines = of_unclear(&row).into_iter();
                    lines.map(|line| line.words).take(2).collect()
                } else {
                    words
                };
                (
                    doubt_symbol(&row.reasons).unwrap_or(IconName::Question),
                    row.who.clone(),
                    subject(&row),
                    words,
                )
            }
        };
        let id = SharedString::from(format!("unclear {}", row.id.0)).into();
        let hover = Hover::new(&id, window, cx).on_change({
            let (session, item) = (self.session.clone(), item.clone());
            move |is_over, cx| {
                let item = item.clone();
                session.update(cx, |_, cx| cx.emit(RowPointed { item, is_over }));
            }
        });
        let is_active = is_focused || hover.is_over();
        let ends = if is_active && !is_group {
            let buttons = decisions(&row);
            let buttons = buttons.map(|decision| decision.icon_button(&self.session, &item));
            div().gap(dp(4.)).children(buttons)
        } else {
            let due = row.due.filter(|_| !is_group).map(|at| {
                let date = Due::stated(at, Utc::now());
                div().text_color(palette.text).child(date.words())
            });
            div()
                .gap(dp(12.))
                .text_color(palette.muted)
                .children(due)
                .child(DateLabel::new(row.at).short())
                .children(stamp)
        };
        let place = t!("place.unclear");
        hover
            .track(row_frame(id, 36., is_focused, window, cx))
            .aria_label(format!("{place}, {who}, {what}, {}", why.join(", ")))
            .on_click({
                let session = self.session.clone();
                move |_, _, cx| {
                    session.update(cx, |session, cx| session.open_item(item.clone(), cx));
                }
            })
            .child(Edge::Unclear)
            .child(
                div()
                    .w(dp(columns.who))
                    .pr(dp(24.))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .child(icon(mark, dp(16.), palette.ink)),
            )
            .child(
                div()
                    .w(dp(columns.what - columns.who))
                    .pr(dp(12.))
                    .flex_none()
                    .truncate()
                    .child(who),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(dp(10.))
                    .overflow_hidden()
                    .child(div().flex_none().max_w_full().truncate().child(what))
                    .child(reasons_beside(why, cx)),
            )
            .child(ends.ml(dp(12.)).flex().flex_none().items_center())
            .into_any_element()
    }
}

pub fn subject(row: &UnclearRow) -> String {
    if row.subject.trim().is_empty() {
        t!("mail.no_subject").into_owned()
    } else {
        row.subject.clone()
    }
}
