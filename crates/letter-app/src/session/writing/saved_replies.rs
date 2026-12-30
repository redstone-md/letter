//! Texts that the user writes again and again, as they are shown.

use std::sync::Arc;

use gpui::{App, Context};
use letter_settings::{ReplyBook, ReplyError, SavedReply};
use rust_i18n::t;

use crate::{session::Session, shared::errors::describe};

/// `Session::area::<SavedReplies>()`.
#[derive(Default)]
pub struct SavedReplies {
    /// Sorted by name.
    pub list: Arc<Vec<SavedReply>>,
    /// The file is damaged, and this is what a copy of it holds.
    pub fault: Option<String>,
    pub is_read: bool,
}

/// What the user reads when a reply cannot be kept like this.
pub fn reply_fault(error: ReplyError) -> String {
    match error {
        ReplyError::Nameless => t!("replies.nameless").into_owned(),
        ReplyError::NameTaken(name) => t!("replies.name_taken", name = name).into_owned(),
        ReplyError::Unknown(name) => t!("replies.unknown", name = name).into_owned(),
        ReplyError::Storage(error) => describe(&error.into()),
    }
}

impl Session {
    /// Reads them anew: another program may have changed the file.
    pub fn read_saved_replies(&mut self, cx: &mut Context<Self>) {
        let book = self.services.replies.clone();
        self.run(
            async move { Ok(tokio::task::spawn_blocking(move || book.list()).await?) },
            cx,
            |session, read, cx| {
                let shown = session.area_mut::<SavedReplies>();
                shown.is_read = true;
                match read {
                    Some(Ok((list, fault))) => {
                        shown.list = Arc::new(list);
                        shown.fault = fault.map(|fault| {
                            let reason = describe(&fault.into());
                            t!("replies.damaged", reason = reason).into_owned()
                        });
                    }
                    Some(Err(error)) => shown.fault = Some(describe(&error.into())),
                    None => {}
                }
                cx.notify();
            },
        );
    }

    fn change_replies<T: Send + 'static>(
        &mut self,
        change: impl FnOnce(&ReplyBook) -> T + Send + 'static,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let book = self.services.replies.clone();
        let work = move |_: &_| Ok(change(&book));
        self.write_down(work, cx, |session, done, cx| {
            if let Some(done) = done {
                then(session, done, cx);
            }
            session.read_saved_replies(cx);
        });
    }

    /// Keeps a reply, in the place of the one with the name `former` if there
    /// is one. `then` hears why it is not kept.
    pub fn save_reply(
        &mut self,
        reply: SavedReply,
        former: Option<String>,
        cx: &mut Context<Self>,
        then: impl FnOnce(Option<String>, &mut App) + 'static,
    ) {
        let name = reply.name.clone();
        let change = move |book: &ReplyBook| match former {
            Some(former) => book.replace(&former, reply),
            None => book.add(reply),
        };
        self.change_replies(change, cx, move |session, done, cx| {
            let fault = done.err().map(reply_fault);
            if fault.is_none() {
                session.inform(t!("replies.saved", name = name), cx);
            }
            cx.defer(move |cx| then(fault, cx));
        });
    }

    pub fn remove_reply(&mut self, name: String, cx: &mut Context<Self>) {
        let change = move |book: &ReplyBook| book.remove(&name);
        self.change_replies(change, cx, |session, done, cx| match done {
            Ok(removed) => {
                let words = t!("replies.removed", name = removed.name);
                session.inform_undoable(words, cx, move |session, cx| {
                    session.save_reply(removed, None, cx, |_, _| {});
                });
            }
            Err(error) => session.inform(reply_fault(error), cx),
        });
    }
}
