//! Keeps the dossier of the open thread up to date.

use std::sync::Arc;

use gpui::{App, AppContext, Context};
use letter_mail::MessageId;

use super::{
    Reader,
    dossier::{Dossier, DossierReader, Letter, ThreadKey, Trust},
};
use crate::session::Session;

/// What a dossier was read from. Another one is read when it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    thread: ThreadKey,
    /// The board is replaced as a whole whenever a case or a place changed.
    board: usize,
    decided: usize,
}

impl Reading {
    fn of(session: &Session) -> Self {
        Self {
            thread: ThreadKey::of(&session.mail.thread),
            board: Arc::as_ptr(&session.attention.board).addr(),
            decided: session.attention.done.len(),
        }
    }
}

impl Reader {
    pub(super) fn dossier_reader(&self, cx: &App) -> DossierReader {
        let services = &self.session.read(cx).services;
        DossierReader::new(services.store.clone(), services.work.clone())
    }

    /// Reads the dossier when the thread or its case changed.
    pub(super) fn follow_dossier(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.mail.thread.is_empty() {
            self.dossier = None;
            self.dossier_of = None;
            return;
        }
        let wanted = Reading::of(session);
        if self.dossier_of.as_ref() == Some(&wanted) {
            return;
        }
        let known = self.dossier_of.replace(wanted.clone());
        // What is known of the same thread stays on screen meanwhile.
        if known.is_none_or(|known| !known.thread.is_same_thread(&wanted.thread)) {
            self.dossier = None;
            self.links.clear();
        }
        self.read_dossier(cx);
    }

    /// Reads it again after a change that the session does not know of.
    pub(super) fn read_dossier(&mut self, cx: &mut Context<Self>) {
        let reader = self.dossier_reader(cx);
        let thread = self.session.read(cx).mail.thread.clone();
        let reading = cx.background_spawn(async move { reader.read(&thread) });
        // A newer request replaces the task and with it the older answer.
        self.reading = cx.spawn(async move |this, cx| {
            let dossier = reading.await.unwrap_or_else(|error| {
                tracing::warn!(%error, "a thread is shown without what is known of it");
                Dossier::default()
            });
            this.update(cx, |this, cx| {
                this.dossier = Some(dossier);
                this.looking_up = this.look_up_links(cx);
                cx.notify();
            })
            .ok();
        });
    }

    /// Whether the sender of a message may be believed.
    pub(super) fn trust(&self, id: MessageId) -> Trust {
        self.letter_of(id).map_or(Trust::Unchecked, Letter::trust)
    }
}
