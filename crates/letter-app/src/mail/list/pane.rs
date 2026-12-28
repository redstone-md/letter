use std::ops::Range;

use gpui::{AnyElement, Context, Entity, FocusHandle, Focusable, Window, div, prelude::*};
use letter_mail::MessageId;
use letter_settings::Density;
use rust_i18n::t;

use super::{
    lines::{Anchor, Line, Lines},
    row_parts::RowStyle,
    scale::Grip,
};
use crate::{
    accounts::fault_line,
    session::{ListKey, Session},
    shared::ui::{LongList, SmoothScroll, TextField, TextFieldEvent, TypeScale, dp},
};

/// Messages or chats, under a head that says which.
pub struct ListPane {
    pub(super) session: Entity<Session>,
    pub(super) search: Entity<TextField>,
    pub(super) place: LongList,
    pub(super) grip: Grip,
    smooth: SmoothScroll,
    pub(super) lines: Lines,
    /// The order of the rows that `lines` was made from.
    arranged: Option<(u64, bool)>,
    /// What stood at the top of the screen in the last frame.
    anchor: Option<Anchor>,
    shown: Option<ListKey>,
    cursor: Option<MessageId>,
    /// The button that says yes to a question about many messages.
    pub(super) yes: FocusHandle,
    pub(super) is_asking: bool,
    pub(super) has_bar: bool,
    pub(super) is_bar_moving: bool,
}

impl ListPane {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let search = cx.new(|cx| TextField::new(t!("list.search"), cx).frameless());
        cx.subscribe(&search, |this, search, event: &TextFieldEvent, cx| {
            if *event != TextFieldEvent::Changed {
                return;
            }
            let query = search.read(cx).text().to_owned();
            if query != this.session.read(cx).mail.query {
                this.session
                    .update(cx, |session, cx| session.search(&query, cx));
            }
        })
        .detach();
        let place = LongList::default();
        let mut pane = Self {
            smooth: place.smooth(),
            session: session.clone(),
            search,
            place,
            grip: Grip::default(),
            lines: Lines::default(),
            arranged: None,
            anchor: None,
            shown: None,
            cursor: None,
            yes: cx.focus_handle(),
            is_asking: false,
            has_bar: false,
            is_bar_moving: false,
        };
        pane.follow_session(session, cx);
        pane
    }

    /// The sidebar shows the field while it has room for it.
    pub fn search_field(&self) -> Entity<TextField> {
        self.search.clone()
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        // Opening a folder clears the query; the field has to show that.
        if session.read(cx).mail.query.is_empty() && !self.search.read(cx).text().is_empty() {
            self.search.update(cx, |search, cx| search.set_text("", cx));
        }
        let is_on_desk = !session.read(cx).has_rail();
        self.search
            .update(cx, |search, _| search.set_on_desk(is_on_desk));
        self.arrange(session.read(cx));
        let mail = &session.read(cx).mail;
        if mail.listed != self.shown {
            self.shown = mail.listed.clone();
            self.smooth.stop();
            self.place.go_to_start();
        } else if mail.cursor != self.cursor
            && let Some(line) = self.line_of_cursor(session.read(cx))
        {
            self.smooth.stop();
            self.place.reveal(line);
        }
        self.cursor = session.read(cx).mail.cursor;
        cx.notify();
    }

    /// The first row takes its heading along, the last one what stands below it.
    fn line_of_cursor(&self, session: &Session) -> Option<usize> {
        let row = session.position(session.mail.cursor?)?;
        let line = self.lines.line_of(row)?;
        Some(match row {
            0 => 0,
            _ if row + 1 == session.mail.rows.len() => self.lines.len() - 1,
            _ => line,
        })
    }

    /// Lays the lines out anew when the order of the messages changed. What is
    /// in sight stays there, whatever came above.
    fn arrange(&mut self, session: &Session) {
        let rows = &session.mail.rows;
        let notes = session.end_notes();
        if session.is_messenger() {
            self.arranged = None;
            self.lines = Lines::plain(session.mail.chats.len(), notes);
            return self.place.set_lines(self.lines.len());
        }
        let is_by_day = has_days(session);
        let is_same = self.arranged == Some((rows.version(), is_by_day));
        if is_same && self.lines.notes() == notes {
            return;
        }
        let (top, cut) = self.place.top();
        let anchor = self.anchor.take().filter(|_| !self.place.is_at_start());
        self.lines = if is_by_day {
            Lines::by_day(rows.order(), notes)
        } else {
            Lines::plain(rows.len(), notes)
        };
        self.place.set_lines(self.lines.len());
        let line = anchor.and_then(|anchor| self.lines.line_of_anchor(anchor, rows.order()));
        if let Some(line) = line.filter(|line| *line != top) {
            self.place.restore(line, cut);
        }
        self.arranged = Some((rows.version(), is_by_day));
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.lines.is_empty() {
            // What the end of the list says counts all the more here.
            let style = self.style(cx);
            let notes = self.lines.notes().iter();
            let notes = notes.map(|note| self.note(*note, style, cx));
            return div()
                .size_full()
                .flex()
                .flex_col()
                .children(notes)
                .child(self.nothing(cx).flex_1())
                .into_any_element();
        }
        let style = self.style(cx);
        let rows = self.place.show(style.height(), cx, move |this, range, cx| {
            this.follow_view(&range, cx);
            this.draw(range, style, cx)
        });
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.smooth.wrap(rows)),
            )
            .children(self.scale(cx))
            .into_any_element()
    }

    /// Whether months stand beside the list.
    pub(super) fn has_scale(&self, cx: &Context<Self>) -> bool {
        let session = self.session.read(cx);
        session.is_wide() && has_days(session)
    }

    fn style(&self, cx: &Context<Self>) -> RowStyle {
        let session = self.session.read(cx);
        RowStyle {
            is_wide: session.is_wide(),
            is_compact: session.settings.appearance.density == Density::Compact,
            shows_account: session.mail.account_filter.is_none() && session.accounts.len() > 1,
            is_under_day: has_days(session),
            is_cramped: session.is_cramped,
            has_boxes: session.selection().is_some(),
        }
    }

    /// Tells the session which rows have to be here.
    fn follow_view(&mut self, range: &Range<usize>, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.is_messenger() {
            return;
        }
        let order = session.mail.rows.order();
        self.anchor = self.lines.anchor(range.start, order);
        let mut rows = range.clone().filter_map(|line| match self.lines.at(line) {
            Some(Line::Row(row)) => Some(row),
            _ => None,
        });
        let Some(first) = rows.next() else { return };
        let view = first..rows.next_back().unwrap_or(first) + 1;
        if session.mail.view != view {
            self.session
                .update(cx, |session, cx| session.show_rows(view, cx));
        }
    }
}

/// Days stand above the rows where there is room for them. The results of a
/// search are few, and their dates are part of the answer.
pub(super) fn has_days(session: &Session) -> bool {
    session.is_wide() && session.mail.query.is_empty()
}

impl Render for ListPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = self.bulk_bar(window, cx);
        let filter = self.session.read(cx).mail.account_filter.clone();
        let fault = filter.and_then(|id| fault_line(&self.session, &id, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(self.head(cx))
            .children(fault.map(|fault| div().flex_none().p(dp(8.)).child(fault)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.list(cx)),
            )
            .children(bar)
    }
}
