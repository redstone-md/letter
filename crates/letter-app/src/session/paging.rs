//! Reads the rows around the part of a list that is on the screen.

use std::ops::Range;

use gpui::{AppContext, Context};
use letter_mail::MessageId;

use super::{Session, row_facts::read_rows};

/// Rows that are read ahead on each side: about ten screens.
const AHEAD: usize = 300;
/// A row that is this near and not here starts the reading.
const NEAR: usize = 120;

impl Session {
    /// The rows that are kept for a part of a list.
    pub(super) fn surroundings(view: &Range<usize>, length: usize) -> Range<usize> {
        let end = (view.end + AHEAD).min(length);
        view.start.saturating_sub(AHEAD).min(end)..end
    }

    /// Told by the list with every frame that shows other rows.
    pub fn show_rows(&mut self, view: Range<usize>, cx: &mut Context<Self>) {
        if self.mail.view != view {
            self.mail.view = view;
            self.read_missing(cx);
        }
    }

    /// Reads what is missing on the screen first, then what is near it.
    pub(super) fn read_missing(&mut self, cx: &mut Context<Self>) {
        if self.mail.paging.is_some() {
            return;
        }
        let (view, rows) = (self.mail.view.clone(), &self.mail.rows);
        let mut ids = rows.missing(view.clone());
        if ids.is_empty() {
            let near = view.start.saturating_sub(NEAR)..view.end + NEAR;
            if rows.missing(near).is_empty() {
                return;
            }
            ids = rows.missing(Self::surroundings(&view, rows.len()));
        }
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move { read_rows(&store, &ids) });
        self.mail.paging = Some(cx.spawn(async move |this, cx| {
            let result = reading.await;
            this.update(cx, |session, cx| {
                session.mail.paging = None;
                match result {
                    // Those that are gone leave the order with the next reading.
                    Ok(rows) if rows.is_empty() => return,
                    Ok(rows) => session.mail.rows.take(rows),
                    Err(error) => return session.report(error),
                }
                let (view, cursor) = (session.mail.view.clone(), session.mail.cursor);
                session.mail.rows.trim(&view, cursor);
                session.read_missing(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// Where a message of the list stands.
    pub fn position(&self, id: MessageId) -> Option<usize> {
        self.mail.rows.position(id)
    }
}
