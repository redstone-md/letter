use std::ops::Range;

use gpui::{
    AnyElement, Context, Entity, Focusable, ScrollStrategy, SharedString, UniformListScrollHandle,
    Window, div, prelude::*, px, uniform_list,
};
use letter_mail::MessageId;
use letter_settings::{Density, Layout, MailMode};
use rust_i18n::t;

use super::message_row::{MessageRow, RowStyle};
use crate::{
    messenger::ChatRow,
    session::{ListKey, Session},
    shared::{
        palette::Palette,
        ui::{
            IconButton, IconName, ListMotion, Segmented, SmoothScroll, TextField, TextFieldEvent,
            empty_state, icon,
        },
    },
};

/// Search, the view switch, and messages or chats.
pub struct ListPane {
    session: Entity<Session>,
    search: Entity<TextField>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
    motion: ListMotion,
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
            motion: ListMotion::default(),
            shown: None,
            cursor: None,
        };
        pane.follow_session(session, cx);
        pane
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        // Opening a folder clears the query; the field has to show that.
        if session.read(cx).mail.query.is_empty() && !self.search.read(cx).text().is_empty() {
            self.search.update(cx, |search, cx| search.set_text("", cx));
        }
        let session = session.read(cx);
        let is_new_list = session.mail.listed != self.shown;
        if session.is_messenger() {
            let keys = session
                .mail
                .chats
                .iter()
                .map(|chat| ListMotion::key((&chat.account, &chat.key)));
            self.motion.follow(keys, is_new_list);
        } else {
            let keys = session
                .mail
                .messages
                .iter()
                .map(|message| message.id.0 as u64);
            self.motion.follow(keys, is_new_list);
        }
        if is_new_list {
            self.shown = session.mail.listed.clone();
            self.smooth.stop();
            self.scroll.scroll_to_item_strict(0, ScrollStrategy::Top);
        } else if session.mail.cursor != self.cursor
            && let Some(index) = session.mail.cursor.and_then(|id| session.position(id))
        {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
        self.cursor = session.mail.cursor;
        cx.notify();
    }

    fn mode_switch(&self, cx: &Context<Self>) -> Segmented {
        let session = self.session.clone();
        let labels: Vec<SharedString> = ["mode.mail", "mode.messenger"]
            .map(|key| t!(key).into_owned().into())
            .to_vec();
        let selected = usize::from(self.session.read(cx).is_messenger());
        Segmented::new("mode", labels, selected, move |index, _, cx| {
            let mode = if index == 0 {
                MailMode::Mail
            } else {
                MailMode::Messenger
            };
            session.update(cx, |session, cx| session.set_mode(mode, cx));
        })
    }

    fn layout_switch(&self, cx: &Context<Self>) -> IconButton {
        let (icon, label, layout) = if self.session.read(cx).is_wide() {
            (IconName::Columns, t!("list.split"), Layout::Split)
        } else {
            (IconName::Rows, t!("list.wide"), Layout::List)
        };
        IconButton::new("layout", icon, label).on_click(cx.listener(move |this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.set_layout(layout, cx));
        }))
    }

    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let (is_wide, is_messenger) = (session.is_wide(), session.is_messenger());
        let search = div()
            .h(px(34.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(8.))
            .bg(palette.raised)
            .text_size(px(13.5))
            .child(icon(IconName::Search, px(15.), palette.muted))
            .child(self.search.clone());
        let switches = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_2()
            .child(self.mode_switch(cx))
            .when(!is_messenger, |this| this.child(self.layout_switch(cx)));
        div()
            .flex_none()
            .p_3()
            .flex()
            .gap_2()
            .border_b_1()
            .border_color(palette.border)
            .map(|this| {
                if is_wide {
                    this.items_center()
                        .child(search.flex_1().min_w_0())
                        .child(switches)
                } else {
                    this.flex_col().child(switches).child(search)
                }
            })
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let count = if session.is_messenger() {
            session.mail.chats.len()
        } else {
            session.mail.messages.len()
        };
        if count == 0 {
            let text = if session.mail.query.is_empty() {
                t!("list.empty")
            } else {
                t!("list.nothing_found")
            };
            return empty_state(IconName::Inbox, text.into_owned(), cx).into_any_element();
        }
        let list = uniform_list(
            "rows",
            count,
            cx.processor(|this, range: Range<usize>, _, cx| this.rows(range, cx)),
        )
        .track_scroll(&self.scroll)
        .size_full();
        self.smooth.wrap(list).into_any_element()
    }

    fn rows(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        let session = self.session.read(cx);
        let is_compact = session.settings.appearance.density == Density::Compact;
        let style = RowStyle {
            is_wide: session.is_wide(),
            is_compact,
            shows_account: session.mail.account_filter.is_none() && session.accounts.len() > 1,
        };
        let first = range.start;
        range
            .filter_map(|index| {
                let (row, key, height) = if session.is_messenger() {
                    let chat = session.mail.chats.get(index)?.clone();
                    let key = ListMotion::key((&chat.account, &chat.key));
                    let row = ChatRow {
                        session: self.session.clone(),
                        is_open: session.mail.open_chat.as_ref().is_some_and(|open| {
                            open.chat.key == chat.key && open.chat.account == chat.account
                        }),
                        chat,
                        key,
                        is_compact,
                    };
                    let height = row.height();
                    (row.into_any_element(), key, height)
                } else {
                    let message = session.mail.messages.get(index)?.clone();
                    let key = message.id.0 as u64;
                    let row = MessageRow {
                        session: self.session.clone(),
                        is_current: session.mail.cursor == Some(message.id),
                        message,
                        style,
                    };
                    (row.into_any_element(), key, style.height())
                };
                Some(
                    self.motion
                        .apply(row, key, index.saturating_sub(first), height),
                )
            })
            .collect()
    }
}

impl Render for ListPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.list(cx)),
            )
    }
}
