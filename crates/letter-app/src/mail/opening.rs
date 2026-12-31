//! Keeps the dossier of the open thread up to date.

use std::{sync::Arc, time::Duration};

use futures::future::select;
use gpui::{App, AppContext, Context};
use letter_mail::MessageId;

use super::{
    Reader,
    dossier::{DossierReader, Letter, ThreadKey, Trust},
};
use crate::{
    session::{Session, attention_state::Board},
    translation::Translations,
};

/// The text of a mail never waits longer for the name of its language.
const PATIENCE: Duration = Duration::from_millis(300);

/// What a dossier was read from. Another one is read when it changes.
#[derive(Clone)]
pub struct Reading {
    thread: ThreadKey,
    selected: Option<MessageId>,
    /// The board is replaced as a whole whenever a case or a place changed. It
    /// is held, so that no later one can stand at the same address.
    board: Arc<Board>,
    /// A command that is done may leave the board as it was.
    decided: usize,
    mail: u64,
}

impl Reading {
    fn of(session: &Session) -> Self {
        Self {
            thread: ThreadKey::of(&session.mail.thread),
            selected: session.mail.selected,
            board: session.attention.board.clone(),
            decided: session.attention.decided,
            mail: session.mail.readings,
        }
    }

    fn is_current(&self, wanted: &Self) -> bool {
        self.thread == wanted.thread
            && self.selected == wanted.selected
            && Arc::ptr_eq(&self.board, &wanted.board)
            && self.decided == wanted.decided
            && self.mail == wanted.mail
    }
}

impl Reader {
    pub(super) fn dossier_reader(&self, cx: &App) -> DossierReader {
        let session = self.session.read(cx);
        DossierReader::new(&session.services, session.settings.notifications.clone())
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
        let known = self.dossier_of.as_ref();
        if known.is_some_and(|known| known.is_current(&wanted)) {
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
        let mail = &self.session.read(cx).mail;
        let (thread, selected) = (mail.thread.clone(), mail.selected);
        let reading = cx.background_spawn(async move { reader.read(&thread, selected) });
        let translations = self.session.read(cx).area::<Translations>();
        let hearing = translations.and_then(|it| it.hearing.clone());
        // A newer request replaces the task and with it the older answer.
        self.reading = cx.spawn(async move |this, cx| {
            let result = reading.await;
            // An offer to translate stands above the text, which must not move
            // once it is there.
            if let Some(hearing) = hearing {
                let patience = cx.background_executor().timer(PATIENCE);
                select(hearing, patience).await;
            }
            this.update(cx, |this, cx| {
                match result {
                    Ok(dossier) => {
                        this.dossier = Some(dossier);
                        this.looking_up = this.look_up_links(cx);
                        this.translate_open(cx);
                    }
                    // A missing card would look like a mail without a date.
                    Err(fault) => {
                        this.dossier.get_or_insert_default();
                        this.session.update(cx, |session, cx| {
                            session.report(fault);
                            cx.notify();
                        });
                    }
                }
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
