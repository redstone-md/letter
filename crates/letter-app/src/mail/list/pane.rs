use std::ops::Range;

use gpui::{AnyElement, Context, Entity, Pixels, Window, div, prelude::*};
use letter_mail::MessageId;
use letter_settings::Density;

use super::{
    lines::{Anchor, Line, Lines},
    row_parts::{RowStyle, placeholder_rows},
    scale::Grip,
};
use crate::{
    accounts::fault_line,
    session::{ListKey, Session},
    shared::{
        patience::LongWait,
        ui::{LongList, SmoothScroll, TypeScale, dp},
    },
};

/// Messages or chats, under a head that says which.
pub struct ListPane {
    pub(super) session: Entity<Session>,
    pub(super) place: LongList,
    pub(super) grip: Grip,
    pub smooth: SmoothScroll,
    pub(super) lines: Lines,
    /// The order of the rows that `lines` was made from.
    arranged: Option<(u64, bool)>,
    /// What stood at the top of the screen in the last frame.
    anchor: Option<Anchor>,
    shown: Option<ListKey>,
    /// Whether the rows say of which account they are. Like the days above them
    /// it belongs to the list that is here, not to the one on its way.
    shows_account: bool,
    cursor: Option<MessageId>,
    visit: u64,
    /// Since an open mail stands over the rows. Once it has faded in nobody
    /// sees them, and they would be half of the work of every frame.
    covered: Option<LongWait>,
    /// The button that says yes to a question about many messages.
    pub(super) has_bar: bool,
    pub(super) is_bar_moving: bool,
    /// The width of the bar, once it was drawn.
    pub(super) width: Option<Pixels>,
}

impl ListPane {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let place = LongList::default();
        let mut pane = Self {
            smooth: place.smooth(),
            session: session.clone(),
            place,
            grip: Grip::default(),
            lines: Lines::default(),
            arranged: None,
            anchor: None,
            shown: None,
            shows_account: false,
            cursor: None,
            visit: 0,
            covered: None,
            has_bar: false,
            is_bar_moving: false,
            width: None,
        };
        pane.follow_session(session, cx);
        pane
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        self.arrange(session.read(cx));
        self.covered = match self.covered.take() {
            _ if !session.read(cx).is_list_covered() => None,
            None => Some(LongWait::begin(cx)),
            since => since,
        };
        if session.read(cx).is_list_coming() {
            // The list begins at its top in the frame that brings its rows.
            return cx.notify();
        }
        let mail = &session.read(cx).mail;
        let visits = session.read(cx).visits;
        self.shows_account = session.read(cx).accounts.len() > 1
            && (mail.account_filter.is_none() || session.read(cx).is_search());
        if mail.listed != self.shown || visits != self.visit {
            self.visit = visits;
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
        let notes = match session.is_list_coming() {
            true => self.lines.notes().to_vec(),
            false => session.end_notes(),
        };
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
        let session = self.session.read(cx);
        if session.are_rows_gone() {
            return placeholder_rows(self.style(cx), cx).into_any_element();
        }
        if self.lines.is_empty() && session.is_list_coming() {
            // Nobody knows yet whether it is empty.
            return div().into_any_element();
        }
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
                .child(
                    self.nothing(cx)
                        .debug_selector(|| "nothing".into())
                        .flex_1(),
                )
                .into_any_element();
        }
        let style = self.style(cx);
        let rows = self.place.show(style.height(), cx, move |this, range, cx| {
            this.follow_view(&range, cx);
            if this.covered.as_ref().is_some_and(LongWait::is_long) {
                return Vec::new();
            }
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
            shows_account: self.shows_account,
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
    let listed = session.mail.listed.as_ref();
    session.is_wide() && !listed.is_some_and(|listed| listed.is_search)
}

impl Render for ListPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = self.bulk_bar(window, cx);
        self.place.follow_end(self.has_bar);
        let session = self.session.read(cx);
        let filter = session.mail.account_filter.clone();
        let filter = filter.filter(|id| !session.is_asked_anew(id));
        let fault = filter.and_then(|id| fault_line(&self.session, &id, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(self.head(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.list(cx)),
            )
            // Below the rows: it comes and goes by itself.
            .children(fault.map(|fault| div().flex_none().p(dp(8.)).child(fault)))
            .children(bar)
    }
}
