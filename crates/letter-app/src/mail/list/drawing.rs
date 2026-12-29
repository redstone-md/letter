//! What stands on each line of the list.

use std::ops::Range;

use gpui::{AnyElement, Context, div, prelude::*};

use super::{
    ListPane,
    ends::day_line,
    lines::Line,
    row::MessageRow,
    row_parts::{RowStyle, blank_row},
};
use crate::{messenger::ChatRow, session::Session};

impl ListPane {
    pub(super) fn draw(
        &self,
        range: Range<usize>,
        style: RowStyle,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        range
            .map(|line| match self.lines.at(line) {
                Some(Line::Day(day)) => day_line(day, style, cx),
                Some(Line::Quiet(day, count)) => self.quiet_line(day, count, style, cx),
                Some(Line::Note(note)) => self.note(note, style, cx),
                Some(Line::Row(row)) => self.row(row, style, cx),
                None => div().into_any_element(),
            })
            .collect()
    }

    fn row(&self, row: usize, style: RowStyle, cx: &Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        if session.is_messenger() {
            return self.chat_row(row, style.is_compact, session);
        }
        let Some(id) = session.mail.rows.id_at(row) else {
            return div().into_any_element();
        };
        let Some(known) = session.mail.rows.get(id).cloned() else {
            return blank_row(id, style, cx);
        };
        MessageRow {
            session: self.session.clone(),
            is_current: session.mail.cursor == Some(id),
            is_ticked: session.selection().is_some_and(|it| it.has(id)),
            facts: known.facts,
            message: known.message,
            style,
        }
        .into_any_element()
    }

    fn chat_row(&self, index: usize, is_compact: bool, session: &Session) -> AnyElement {
        let Some(chat) = session.mail.chats.get(index).cloned() else {
            return div().into_any_element();
        };
        let open = session.mail.open_chat.as_ref();
        let row = ChatRow {
            session: self.session.clone(),
            is_open: open
                .is_some_and(|open| open.chat.key == chat.key && open.chat.account == chat.account),
            chat,
            is_compact,
        };
        row.into_any_element()
    }
}
