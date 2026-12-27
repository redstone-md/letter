use gpui::{
    AnyElement, Context, Entity, Focusable, SharedString, Window, div, prelude::*, px, uniform_list,
};
use letter_settings::{Density, MailMode};
use rust_i18n::t;

use super::message_row::message_row;
use crate::{
    messenger::chat_row,
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, Segmented, TextField, TextFieldEvent, empty_state, icon},
    },
    workspace::Compose,
};

/// The middle column: search, the view switch, and messages or chats.
pub struct ListPane {
    session: Entity<Session>,
    search: Entity<TextField>,
}

impl ListPane {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let search = cx.new(|cx| TextField::new(t!("list.search"), cx).frameless());
        cx.subscribe(&search, |this, search, _: &TextFieldEvent, cx| {
            let query = search.read(cx).text().to_owned();
            if query != this.session.read(cx).query {
                this.session
                    .update(cx, |session, cx| session.search(&query, cx));
            }
        })
        .detach();
        Self { session, search }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    /// Opening a folder clears the query; the field has to show that.
    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        if session.read(cx).query.is_empty() && !self.search.read(cx).text().is_empty() {
            self.search.update(cx, |search, cx| search.set_text("", cx));
        }
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        let messenger = self.session.read(cx).is_messenger();
        let session = self.session.clone();
        let labels: Vec<SharedString> = ["mode.mail", "mode.messenger"]
            .map(|key| t!(key).into_owned().into())
            .to_vec();
        div()
            .flex_none()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .border_b_1()
            .border_color(palette.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Segmented::new(
                        "mode",
                        labels,
                        usize::from(messenger),
                        move |index, _, cx| {
                            let mode = if index == 0 {
                                MailMode::Mail
                            } else {
                                MailMode::Messenger
                            };
                            session.update(cx, |session, cx| session.set_mode(mode, cx));
                        },
                    ))
                    .when(messenger, |this| {
                        // The sidebar with the large button is hidden in this mode.
                        this.child(
                            IconButton::new(
                                "compose-chat",
                                IconName::Compose,
                                t!("action.compose"),
                            )
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(Compose), cx);
                            }),
                        )
                    }),
            )
            .child(
                div()
                    .h(px(34.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(7.))
                    .bg(palette.raised)
                    .text_size(px(13.5))
                    .child(icon(IconName::Search, px(15.), palette.muted))
                    .child(self.search.clone()),
            )
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let messenger = session.is_messenger();
        let count = if messenger {
            session.chats.len()
        } else {
            session.messages.len()
        };
        if count == 0 {
            let text = if session.query.is_empty() {
                t!("list.empty")
            } else {
                t!("list.nothing_found")
            };
            return empty_state(IconName::Inbox, text.into_owned(), cx).into_any_element();
        }
        let id = if messenger { "chats" } else { "messages" };
        uniform_list(
            id,
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let session = this.session.read(cx);
                let compact = session.settings.appearance.density == Density::Compact;
                range
                    .filter_map(|index| {
                        if messenger {
                            let chat = session.chats.get(index)?;
                            Some(chat_row(&this.session, session, index, chat, compact, cx))
                        } else {
                            let message = session.messages.get(index)?;
                            Some(message_row(
                                &this.session,
                                session,
                                index,
                                message,
                                compact,
                                cx,
                            ))
                        }
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .size_full()
        .into_any_element()
    }
}

impl Render for ListPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .child(div().flex_1().min_h_0().child(self.list(cx)))
    }
}
