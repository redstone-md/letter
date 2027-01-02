//! What counts as read. It changes the mail on the server, so only mail that
//! was really on the screen does.

use std::{sync::Arc, time::Duration};

use gpui::Context;
use letter_mail::{MailChange, MessageId};

use super::Session;
use crate::app::dispatch::OPENED;

/// Whoever only passes by has not read it.
pub const LOOKED_AT: Duration = Duration::from_millis(1500);

impl Session {
    /// The open thread was asked for.
    pub(super) fn mark_open_as_seen(&mut self, cx: &mut Context<Self>) {
        let open: Vec<_> = self.open_messages().iter().map(|it| it.id).collect();
        self.mark_seen(&open, cx);
    }

    /// The same for a mail that the user reached on the way through a list,
    /// once he stays there.
    pub(super) fn mark_open_as_seen_soon(&mut self, cx: &mut Context<Self>) {
        let selected = self.mail.selected;
        self.mail.looking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOOKED_AT).await;
            this.update(cx, |session, cx| {
                if session.mail.is_reading && session.mail.selected == selected {
                    session.mark_open_as_seen(cx);
                }
            })
            .ok();
        }));
    }

    /// Marks those of the open messages as read that stood on the screen.
    pub fn mark_seen(&mut self, shown: &[MessageId], cx: &mut Context<Self>) {
        let open = self.open_messages().iter();
        let unseen: Vec<MessageId> = open
            .filter(|message| !message.state.seen && shown.contains(&message.id))
            .map(|message| message.id)
            .collect();
        if unseen.is_empty() {
            return;
        }
        // The screen shows it now; the store follows.
        let chat = self.mail.open_chat.iter_mut();
        let in_chat = chat.flat_map(|open| &mut open.messages);
        for message in Arc::make_mut(&mut self.mail.thread)
            .iter_mut()
            .chain(in_chat)
        {
            message.state.seen |= unseen.contains(&message.id);
        }
        for id in &unseen {
            if let Some(row) = self.mail.rows.message_mut(*id) {
                row.state.seen = true;
            }
        }
        let change = MailChange::Seen(true);
        let way_back = self.change_mail(change, unseen, OPENED, cx, |_, _, _| {});
        self.keep_opening(way_back);
    }
}
