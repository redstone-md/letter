//! A mail from the moment it is chosen until it is on the screen. The store
//! may be busy or its disk slow, and the window must not wait for either.

use std::sync::Arc;

use gpui::{AppContext as _, Context, Task};
use letter_core::Place;
use letter_mail::{MailChange, Message, MessageId};

use super::{Session, list_request::load_thread};
use crate::shared::motion::leaving_time;

/// What happens once the mail is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Then {
    /// The user did not choose it himself.
    Nothing,
    Seen,
    /// It is only on the way to another one, perhaps.
    SeenSoon,
}

/// The mail that is read to be shown.
pub struct Arriving {
    pub id: MessageId,
    then: Then,
    /// What the user did to it meanwhile. The thread may have been read before
    /// that was written down.
    changes: Vec<MailChange>,
    _reading: Task<()>,
}

impl Arriving {
    /// Who marks it as unread means that it stays so.
    pub(crate) fn note(&mut self, change: &MailChange) {
        if *change == MailChange::Seen(false) {
            self.then = Then::Nothing;
        }
        self.changes.push(change.clone());
    }

    /// Whether the user said that it is read, or unread.
    pub(crate) fn told_seen(&self) -> Option<bool> {
        self.changes.iter().rev().find_map(|change| match change {
            MailChange::Seen(is_seen) => Some(*is_seen),
            _ => None,
        })
    }
}

impl Session {
    /// Opens a mail over the page the user is on. It is read now.
    pub fn open_message(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.show_message(id, Then::Seen, cx);
    }

    /// The mail is chosen at once, so that keys act on it, and its thread comes
    /// when it is read. The thread before it goes at once: no key may act on a
    /// mail that is not chosen any more.
    pub(super) fn show_message(&mut self, id: MessageId, then: Then, cx: &mut Context<Self>) {
        self.mail.looking = None;
        self.page = self.ground;
        self.module_output = None;
        self.mail.cursor = Some(id);
        self.mail.is_reading = true;
        cx.notify();
        if self.mail.thread.iter().any(|message| message.id == id) {
            return self.stand_before(id, then, cx);
        }
        self.mail.selected = Some(id);
        self.mail.thread = Arc::default();
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move { load_thread(&store, id) });
        // The next mail that is asked for drops this one.
        let reading = cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |session, cx| session.take_thread(id, read, cx))
                .ok();
        });
        self.mail.arriving = Some(Arriving {
            id,
            then,
            changes: Vec::new(),
            _reading: reading,
        });
    }

    fn take_thread(
        &mut self,
        id: MessageId,
        read: anyhow::Result<Vec<Message>>,
        cx: &mut Context<Self>,
    ) {
        let Some(arrived) = self.mail.arriving.take_if(|it| it.id == id) else {
            return;
        };
        cx.notify();
        match read {
            Ok(thread) => {
                self.mail.thread = Arc::new(thread);
                for change in &arrived.changes {
                    self.show_marks(change, &[id]);
                }
                self.stand_before(id, arrived.then, cx);
                self.complete_selected(cx);
            }
            Err(error) => {
                self.report(error);
                self.mail.is_reading = false;
                self.forget_open();
            }
        }
    }

    /// Its thread is here. Only now somebody can have read it.
    fn stand_before(&mut self, id: MessageId, then: Then, cx: &mut Context<Self>) {
        self.mail.selected = Some(asking_in(&self.mail.thread, id));
        match then {
            Then::Nothing => {}
            Then::Seen => self.mark_open_as_seen(cx),
            Then::SeenSoon => self.mark_open_as_seen_soon(cx),
        }
    }

    /// Nothing is open any more, and nothing that is still read may open.
    pub(crate) fn forget_open(&mut self) {
        self.mail.arriving = None;
        self.mail.selected = None;
        self.mail.thread = Arc::default();
    }

    /// Returns to the list. The message stays loaded while it slides away.
    pub fn close_reader(&mut self, cx: &mut Context<Self>) {
        self.mail.is_reading = false;
        self.module_output = None;
        cx.notify();
        if self.mail.arriving.is_some() {
            // There is nothing yet that could slide away.
            return self.forget_open();
        }
        let (closed, time) = (self.mail.selected, leaving_time(cx));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            this.update(cx, |session, cx| {
                if !session.mail.is_reading && session.mail.selected == closed {
                    session.forget_open();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn close_conversation(&mut self) {
        self.mail.is_reading = false;
        self.mail.cursor = None;
        self.forget_open();
        self.mail.open_chat = None;
        self.mail.opening = None;
        self.module_output = None;
    }
}

/// The message that the card and the keys speak of. The own answer asks for
/// nothing; the mail that it answers may still wait for a decision.
fn asking_in(thread: &[Message], opened: MessageId) -> MessageId {
    let is_own = |message: &Message| message.id == opened && message.outgoing;
    let waits = |message: &&Message| {
        !message.outgoing && matches!(message.place, Place::NeedsMe | Place::Unclear)
    };
    let asking = thread.iter().rev().find(waits);
    match asking.filter(|_| thread.iter().any(is_own)) {
        Some(message) => message.id,
        None => opened,
    }
}
