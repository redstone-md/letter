//! A group of unclear mail as a list, with one key for each row.

use std::ops::Range;

use gpui::{
    App, Entity, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, uniform_list,
};
use letter_attention::ReturnItem;

use super::{
    row_frame::{Columns, row_frame},
    unclear_row::{decisions, subject},
};
use crate::{
    accounts::account_stamp,
    session::{
        Session,
        attention_state::{UnclearEntry, UnclearRow},
    },
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Hover, dp},
    },
};

#[derive(IntoElement)]
pub struct GroupRow {
    session: Entity<Session>,
    row: UnclearRow,
}

impl GroupRow {
    pub fn list(session: &Entity<Session>, entry: &UnclearEntry) -> impl IntoElement + use<> {
        let (session, rows) = (session.clone(), entry.rows.clone());
        uniform_list("group", rows.len(), move |range: Range<usize>, _, _| {
            let shown = rows.get(range).unwrap_or_default().iter();
            let row = |row: &UnclearRow| Self {
                session: session.clone(),
                row: row.clone(),
            };
            shown.map(row).collect::<Vec<_>>()
        })
        .size_full()
    }
}

impl RenderOnce for GroupRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let row = self.row;
        let item = ReturnItem::Mail(row.key.clone());
        let session = self.session.read(cx);
        let is_focused = session.attention.cursor.as_ref() == Some(&item);
        let columns = Columns::of(session);
        let stamp = account_stamp(session, &row.account, 22.);
        let id = SharedString::from(format!("in group {}", row.id.0)).into();
        let hover = Hover::new(&id, window, cx);
        let ends = if is_focused || hover.is_over() {
            let buttons = decisions(&row);
            let buttons = buttons.map(|decision| decision.icon_button(&self.session, &item));
            div().gap(dp(4.)).children(buttons)
        } else {
            div()
                .gap(dp(12.))
                .text_color(palette.muted)
                .child(DateLabel::new(row.at).short())
                .children(stamp)
        };
        let title = subject(&row);
        hover
            .track(row_frame(id, 36., is_focused, window, cx))
            .aria_label(format!("{}, {title}", row.who))
            .on_click({
                let session = self.session.clone();
                move |_, _, cx| {
                    session.update(cx, |session, cx| session.focus_item(item.clone(), cx));
                }
            })
            .child(
                div()
                    .w(dp(columns.what - columns.who + 24.))
                    .pl(dp(24.))
                    .pr(dp(12.))
                    .flex_none()
                    .truncate()
                    .child(row.who.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap(dp(10.))
                    .overflow_hidden()
                    .child(div().flex_none().max_w_full().truncate().child(title))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(palette.muted)
                            .child(row.preview.clone()),
                    ),
            )
            .child(ends.ml(dp(12.)).flex().flex_none().items_center())
    }
}
