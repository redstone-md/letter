//! Drafts that somebody opens again.

use chrono::Utc;
use gpui::Context;
use letter_accounts::AccountId;
use letter_attention::MessageKey;
use letter_mail::{Draft, DraftId, DraftNews, MailError, Message, MessageId};
use rust_i18n::t;

use super::{Letter, LetterFile, Sending, Slot};
use crate::{app::dispatch::Dispatch, session::Session};

impl Session {
    /// Shows a draft in the composer. Its letter does not go out meanwhile.
    pub fn open_draft(&mut self, id: DraftId, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| {
            if let Some(letter) = dispatch.letter_of(id)?
                && dispatch.post.recall(letter.id)?.is_none()
            {
                return Err(MailError::AlreadyPosted(letter.id).into());
            }
            Ok((dispatch.drafts.open(id)?, dispatch.unsent()?))
        };
        self.write_down(work, cx, |session, opened, cx| {
            let Some((draft, unsent)) = opened else {
                return;
            };
            session.writing.unsent = unsent;
            session.writing.forget_recalled();
            if draft.is_none() {
                return session.inform(t!("drafts.gone"), cx);
            }
            session.writing.to_open = draft;
            session.compose(cx);
        });
    }

    /// Opens a draft that another program put into the Drafts folder.
    pub fn adopt_draft(&mut self, account: &AccountId, id: MessageId, cx: &mut Context<Self>) {
        let Some(account) = self.account(account).cloned() else {
            return;
        };
        let services = self.services.clone();
        let work = async move {
            let credential = services.credentials.of(&account).await?;
            let drafts = &services.dispatch.drafts;
            Ok(drafts.adopt(&account, &credential, id, Utc::now()).await?)
        };
        self.run(work, cx, |session, draft, cx| {
            if let Some(draft) = draft {
                session.open_draft(draft, cx);
            }
        });
    }

    /// Throws a draft away, with the way back.
    pub fn discard_draft(&mut self, id: DraftId, account: AccountId, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| Ok(dispatch.drafts.discard(id, Utc::now())?);
        self.write_down(work, cx, move |session, done, cx| {
            if done.is_none() {
                return;
            }
            session.call_for_drafts(&account);
            session.inform_undoable(t!("drafts.discarded"), cx, move |session, cx| {
                let work = move |dispatch: &Dispatch| Ok(dispatch.drafts.restore(id)?);
                session.write_down(work, cx, move |session, is_back, cx| {
                    if is_back == Some(false) {
                        session.inform(t!("drafts.gone"), cx);
                    }
                    session.call_for_drafts(&account);
                    session.reload(cx);
                });
            });
            session.reload(cx);
        });
    }

    /// Throws away the letter in an editor, with what was typed last.
    pub fn discard_letter(&mut self, slot: Slot, letter: Letter, cx: &mut Context<Self>) {
        if letter.is_blank() {
            return self.leave_letter(slot, letter, cx);
        }
        let account = letter.account.clone();
        let work = move |dispatch: &Dispatch| slot.save(dispatch, &letter);
        self.write_down(work, cx, |session, id, cx| {
            if let Some(id) = id {
                session.discard_draft(id, account, cx);
            }
        });
    }

    /// Looks for an unfinished answer to one of these messages. `found` runs
    /// only when there is one that no other editor shows and that is not on its
    /// way.
    pub fn find_answer(
        &self,
        messages: Vec<MessageKey>,
        cx: &mut Context<Self>,
        found: impl FnOnce(Letter, Slot, &Self, &mut Context<Self>) + 'static,
    ) {
        let in_composer = self.writing.in_composer;
        let work = move |dispatch: &Dispatch| {
            for key in messages.iter().rev() {
                let id = dispatch.drafts.answering(key)?;
                let id = id.filter(|id| Some(*id) != in_composer);
                if let Some(id) = id
                    && dispatch.letter_of(id)?.is_none()
                {
                    return Ok(dispatch.drafts.open(id)?);
                }
            }
            Ok(None)
        };
        self.write_down(work, cx, |session, draft, cx| {
            if let Some(draft) = draft.flatten() {
                let id = draft.id;
                let letter = Letter::from_stored(draft);
                let slot = Slot::of(id, letter.files.clone());
                found(letter, slot, session, cx);
            }
        });
    }

    /// Lets go of a draft that was opened and is not shown after all.
    pub fn close_draft(&self, slot: &Slot) {
        if let Some(id) = slot.id() {
            self.services.dispatch.drafts.close(id);
        }
    }

    /// The answer to what is open, as the field below it holds it.
    pub fn answer(&self, body: &str, files: Vec<LetterFile>) -> Option<Letter> {
        let messages = self.open_messages();
        // Answer the latest letter from others, or continue one's own.
        let received = messages.iter().rfind(|message| !message.outgoing);
        let parent = received.or(messages.last())?;
        Some(Letter {
            account: parent.account.clone(),
            answers: Some(parent.key.clone()),
            draft: Draft::reply_to(parent, parent.account.as_str(), body.trim()),
            files,
            follow_up: None,
        })
    }

    /// What an answer to the open thread is called while it is on its way.
    pub fn sending_answer(&self) -> Sending {
        let thread = self.open_messages().first();
        let key = thread.map(|message: &Message| message.thread_key.clone());
        key.map_or(Sending::NewMail, Sending::Answer)
    }

    /// Keeps a letter whose editor closes.
    pub(super) fn leave_letter(&mut self, slot: Slot, letter: Letter, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| slot.leave(dispatch, &letter);
        self.write_down(work, cx, |session, account, cx| {
            if let Some(account) = account.flatten() {
                session.call_for_drafts(&account);
                session.reload(cx);
            }
        });
    }

    pub(in crate::session) fn call_for_drafts(&self, account: &AccountId) {
        if let Some(couriers) = &self.couriers {
            couriers.call_for_drafts(account);
        }
    }

    /// Says once what became of the copies on servers.
    pub(in crate::session) fn tell_of_drafts(
        &mut self,
        news: Vec<DraftNews>,
        cx: &mut Context<Self>,
    ) {
        for news in news {
            let words = match news {
                DraftNews::AccountKeepsNone(account) => {
                    t!("drafts.kept_here", account = account.as_str())
                }
                DraftNews::Refused { reason, .. } => t!("drafts.refused", reason = reason),
                DraftNews::CopyGone(_) => t!("drafts.copy_gone"),
            };
            self.inform(words, cx);
        }
        self.reload(cx);
    }
}
