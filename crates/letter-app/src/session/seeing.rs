//! What counts as read. It changes the mail on the server, so only mail that
//! was really on the screen does.

use std::time::Duration;

use gpui::Context;
use letter_mail::MessageId;

use super::Session;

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
        let account = self
            .open_messages()
            .first()
            .map(|open| open.account.clone());
        let account = account.and_then(|id| self.account(&id).cloned());
        let (Some(account), false) = (account, unseen.is_empty()) else {
            return;
        };
        for id in &unseen {
            // The list shows the change now; the server learns in background.
            if let Err(error) = self.services.store.set_seen(*id, true) {
                self.report(error);
            }
        }
        self.reload(cx);
        // Reading empties "From people".
        self.reload_board(cx);
        let gateway = self.services.gateway.clone();
        let work = async move { Ok(gateway.mark_seen(&account, &unseen).await?) };
        self.run(work, cx, |_, _, _| {});
    }
}
