//! What stands on each line of the list, and what stands there instead of it.

use std::ops::Range;

use gpui::{AnyElement, Context, Div, div, prelude::*};
use rust_i18n::t;

use super::{
    ListPane,
    ends::day_line,
    lines::Line,
    row::MessageRow,
    row_parts::{RowStyle, blank_row},
};
use crate::{
    accounts::{last_check, summary},
    messenger::ChatRow,
    session::Session,
    shared::ui::{IconName, empty_state},
};

impl ListPane {
    /// Says why nothing is here: still reading, nothing found, or really
    /// empty, with the time of the last look.
    pub(super) fn nothing(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let mail = &session.mail;
        let is_search = !mail.query.is_empty();
        if !is_search && !session.health.syncing.is_empty() {
            return empty_state(IconName::Refresh, t!("sidebar.syncing").into_owned(), cx);
        }
        let empty = if is_search || !mail.chips.is_empty() {
            t!("list.nothing_found")
        } else if session.is_messenger() {
            t!("chat.empty")
        } else {
            t!("list.empty")
        };
        if (is_search || mail.account_filter.is_none()) && !session.health.is_everything_read() {
            // The words alone would claim too much.
            let empty = empty.trim_end_matches('.');
            return empty_state(
                IconName::Alert,
                format!("{empty}. {}.", summary(session)),
                cx,
            );
        }
        if is_search || !mail.chips.is_empty() {
            return empty_state(IconName::Search, empty.into_owned(), cx);
        }
        let checked = last_check(session, mail.account_filter.as_ref());
        let text = match checked {
            Some(time) => format!("{empty} {}", t!("list.checked", time = time)),
            None => empty.into_owned(),
        };
        empty_state(IconName::Inbox, text, cx)
    }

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
