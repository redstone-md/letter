use std::ops::Range;

use gpui::{
    AnyElement, Context, Div, Entity, Focusable, FontWeight, ScrollStrategy,
    UniformListScrollHandle, Window, div, prelude::*, uniform_list,
};
use letter_mail::{FolderRole, MailScope, MessageId};
use letter_settings::Density;
use rust_i18n::t;

use super::{
    list_entries::{Entry, by_day, line_of, plain},
    message_row::{MessageRow, RowStyle},
};
use crate::{
    accounts::{fault_line, last_check, summary},
    attention::TextLink,
    messenger::ChatRow,
    session::{ListKey, Session},
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{IconName, SmoothScroll, TextField, TextFieldEvent, TypeScale, dp, empty_state},
    },
};

/// Messages or chats, under a head that says which.
pub struct ListPane {
    pub(super) session: Entity<Session>,
    pub(super) search: Entity<TextField>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
    entries: Vec<Entry>,
    shown: Option<ListKey>,
    cursor: Option<MessageId>,
}

impl ListPane {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let search = cx.new(|cx| TextField::new(t!("list.search"), cx).frameless());
        cx.subscribe(&search, |this, search, _: &TextFieldEvent, cx| {
            let query = search.read(cx).text().to_owned();
            if query != this.session.read(cx).mail.query {
                this.session
                    .update(cx, |session, cx| session.search(&query, cx));
            }
        })
        .detach();
        let scroll = UniformListScrollHandle::new();
        let mut pane = Self {
            smooth: SmoothScroll::uniform(&scroll),
            session: session.clone(),
            search,
            scroll,
            entries: Vec::new(),
            shown: None,
            cursor: None,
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
        let session = session.read(cx);
        let mail = &session.mail;
        self.entries = if session.is_messenger() {
            plain(mail.chats.len())
        } else if session.is_wide() && mail.query.is_empty() {
            by_day(&mail.messages)
        } else {
            plain(mail.messages.len())
        };
        if mail.is_cut && !session.is_messenger() {
            self.entries.push(Entry::Cut);
        }
        self.entries.extend(older_line(session));
        if mail.listed != self.shown {
            self.shown = mail.listed.clone();
            self.smooth.stop();
            self.scroll.scroll_to_item_strict(0, ScrollStrategy::Top);
        } else if mail.cursor != self.cursor
            && let Some(line) = mail
                .cursor
                .and_then(|id| line_of(id, &mail.messages, &self.entries))
        {
            self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        }
        self.cursor = mail.cursor;
        cx.notify();
    }

    /// Says why nothing is here: still reading, nothing found, or really
    /// empty, with the time of the last look.
    fn nothing(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let mail = &session.mail;
        let is_search = !mail.query.is_empty();
        if !is_search && !session.health.syncing.is_empty() {
            return empty_state(IconName::Refresh, t!("sidebar.syncing").into_owned(), cx);
        }
        let empty = if is_search {
            t!("list.nothing_found")
        } else if session.is_messenger() {
            t!("chat.empty")
        } else {
            t!("list.empty")
        };
        if mail.account_filter.is_none() && !session.health.is_everything_read() {
            // The words alone would claim too much.
            let empty = empty.trim_end_matches('.');
            return empty_state(
                IconName::Alert,
                format!("{empty}. {}.", summary(session)),
                cx,
            );
        }
        if is_search {
            return empty_state(IconName::Search, empty.into_owned(), cx);
        }
        let checked = last_check(session, mail.account_filter.as_ref());
        let text = match checked {
            Some(time) => format!("{empty} {}", t!("list.checked", time = time)),
            None => empty.into_owned(),
        };
        empty_state(IconName::Inbox, text, cx)
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.entries.is_empty() {
            return self.nothing(cx).into_any_element();
        }
        let list = uniform_list(
            "rows",
            self.entries.len(),
            cx.processor(|this, range: Range<usize>, _, cx| this.lines(range, cx)),
        )
        .track_scroll(&self.scroll)
        .size_full();
        self.smooth.wrap(list).into_any_element()
    }

    fn lines(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        let session = self.session.read(cx);
        let is_compact = session.settings.appearance.density == Density::Compact;
        let style = RowStyle {
            is_wide: session.is_wide(),
            is_compact,
            shows_account: session.mail.account_filter.is_none() && session.accounts.len() > 1,
            is_under_day: session.is_wide() && session.mail.query.is_empty(),
            is_cramped: session.is_cramped,
        };
        self.entries
            .get(range)
            .unwrap_or_default()
            .iter()
            .filter_map(|entry| match entry {
                Entry::Day(day) => Some(day_line(day, style, cx).into_any_element()),
                Entry::Cut => {
                    let count = grouped(session.mail.messages.len() as u64);
                    let text = if session.mail.query.is_empty() {
                        t!("list.cut", count = count)
                    } else {
                        t!("list.cut_search", count = count)
                    };
                    Some(day_line(&text, style, cx).into_any_element())
                }
                Entry::Older(count) => Some(self.older(*count, style, cx).into_any_element()),
                Entry::Row(index) if session.is_messenger() => {
                    self.chat_row(*index, is_compact, session)
                }
                Entry::Row(index) => {
                    let message = session.mail.messages.get(*index)?.clone();
                    let row = MessageRow {
                        session: self.session.clone(),
                        is_current: session.mail.cursor == Some(message.id),
                        facts: session
                            .mail
                            .facts
                            .get(&message.id)
                            .copied()
                            .unwrap_or_default(),
                        message,
                        style,
                    };
                    Some(row.into_any_element())
                }
            })
            .collect()
    }

    fn older(&self, count: u64, style: RowStyle, cx: &Context<Self>) -> Div {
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

    fn chat_row(&self, index: usize, is_compact: bool, session: &Session) -> Option<AnyElement> {
        let chat = session.mail.chats.get(index)?.clone();
        let open = session.mail.open_chat.as_ref();
        let row = ChatRow {
            session: self.session.clone(),
            is_open: open
                .is_some_and(|open| open.chat.key == chat.key && open.chat.account == chat.account),
            chat,
            is_compact,
        };
        Some(row.into_any_element())
    }
}

/// The end of the inbox leads to unread mail that does not count any more.
fn older_line(session: &Session) -> Option<Entry> {
    let mail = &session.mail;
    let is_inbox = matches!(
        mail.scope,
        MailScope::Role {
            role: FolderRole::Inbox,
            ..
        }
    );
    let is_here = is_inbox && mail.query.is_empty() && !session.is_messenger();
    let count = session.older_unread(mail.account_filter.as_ref());
    (is_here && count > 0).then_some(Entry::Older(count))
}

fn day_line(day: &str, style: RowStyle, cx: &Context<ListPane>) -> Div {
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

impl Render for ListPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
    }
}
