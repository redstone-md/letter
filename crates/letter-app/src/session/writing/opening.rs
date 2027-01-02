//! Drafts that somebody opens again.

use chrono::Utc;
use gpui::{App, Context};
use letter_accounts::AccountId;
use letter_attention::MessageKey;
use letter_mail::{DraftId, DraftNews, MessageId, OutgoingId, SendPlan, StoredDraft};
use rust_i18n::t;

use super::{Letter, Slot, leaves_soon};
use crate::{app::dispatch::Dispatch, session::Session};

/// An answer that was begun and is not out.
pub enum FoundAnswer {
    Draft(Box<Letter>, Slot),
    /// It was sent and waits for the user.
    Stopped(OutgoingId),
}

enum Unfinished {
    Draft(Box<StoredDraft>),
    Stopped(OutgoingId),
}

impl Session {
    /// Shows a draft in the composer. Its letter does not go out meanwhile.
    pub fn open_draft(&mut self, id: DraftId, cx: &mut Context<Self>) {
        self.writing.adopting = None;
        // What was chosen for it when it was sent before.
        let content = self.writing.letter_of(id).map(|letter| &letter.content);
        let wish = content.and_then(|content| content.follow_up.clone());
        let plan = content.and_then(|content| content.plan);
        let work = move |dispatch: &Dispatch| {
            let unsent = dispatch.set_aside(id)?;
            Ok((dispatch.drafts.open(id)?, unsent))
        };
        self.write_down(work, cx, move |session, opened, cx| {
            session.writing.forwarding = None;
            let Some((draft, unsent)) = opened else {
                return;
            };
            session.writing.note(unsent);
            if draft.is_none() {
                return session.inform(t!("drafts.gone"), cx);
            }
            session.show_draft(draft, (wish, plan), cx);
        });
    }

    fn show_draft(
        &mut self,
        draft: Option<StoredDraft>,
        (wish, plan): (Option<String>, Option<SendPlan>),
        cx: &mut Context<Self>,
    ) {
        self.writing.to_open = draft;
        self.writing.wish = wish;
        // A time that is over is no time to send it.
        self.writing.plan = plan.filter(|plan| plan.at > Utc::now());
        self.compose(cx);
    }

    /// Moves a letter from another editor into the composer. `opened` says
    /// whether it is there; else it has to stay where it was.
    pub fn open_letter(
        &mut self,
        slot: Slot,
        letter: Letter,
        cx: &mut Context<Self>,
        opened: impl FnOnce(bool, &mut App) + 'static,
    ) {
        self.writing.adopting = None;
        let chosen = (letter.follow_up.clone(), letter.plan);
        let work = move |dispatch: &Dispatch| {
            let id = slot.save(dispatch, &letter)?;
            dispatch.drafts.close(id);
            Ok(dispatch.drafts.open(id)?)
        };
        self.write_down(work, cx, |session, draft, cx| {
            let draft = draft.flatten();
            let is_open = draft.is_some();
            if is_open {
                session.show_draft(draft, chosen, cx);
            }
            cx.defer(move |cx| opened(is_open, cx));
        });
    }

    /// Opens a draft that another program put into the Drafts folder.
    pub fn adopt_draft(&mut self, account: &AccountId, id: MessageId, cx: &mut Context<Self>) {
        let Some(account) = self.account(account).cloned() else {
            return;
        };
        if self.writing.adopting == Some(id) {
            return;
        }
        // The one that was chosen last is opened.
        self.writing.adopting = Some(id);
        cx.notify();
        let services = self.services.clone();
        let work = async move {
            let credential = services.credentials.of(&account).await?;
            let drafts = &services.dispatch.drafts;
            Ok(drafts.adopt(&account, &credential, id, Utc::now()).await?)
        };
        self.run(work, cx, move |session, draft, cx| {
            let adopting = &mut session.writing.adopting;
            let is_wanted = adopting.take_if(|wanted| *wanted == id).is_some();
            if let Some(draft) = draft.filter(|_| is_wanted) {
                session.open_draft(draft, cx);
            }
        });
    }

    /// Throws a draft away, with the way back. Its letter does not go out.
    pub fn discard_draft(&mut self, id: DraftId, account: AccountId, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| {
            // The doubt about a letter that may have arrived waits with the
            // draft, and comes back with it.
            dispatch.set_aside(id)?;
            dispatch.drafts.discard(id, Utc::now())?;
            Ok(dispatch.unsent()?)
        };
        self.write_down(work, cx, move |session, unsent, cx| {
            let Some(unsent) = unsent else {
                return;
            };
            session.writing.note(unsent);
            session.call_for_drafts(&account);
            session.inform_undoable(t!("drafts.discarded"), cx, move |session, cx| {
                let work = move |dispatch: &Dispatch| {
                    let is_back = dispatch.drafts.restore(id)?;
                    Ok((is_back, dispatch.unsent()?))
                };
                session.write_down(work, cx, move |session, done, cx| {
                    let (is_back, unsent) = done.unzip();
                    if let Some(unsent) = unsent {
                        session.writing.note(unsent);
                    }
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

    /// Drops a draft that nobody wrote a word into, without a notice.
    pub(super) fn drop_begun(&mut self, id: DraftId, account: AccountId, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| Ok(dispatch.drafts.discard(id, Utc::now())?);
        self.write_down(work, cx, move |session, _, cx| {
            session.call_for_drafts(&account);
            session.reload(cx);
        });
    }

    /// Throws away the letter in an editor, with what was typed last.
    pub fn discard_letter(&mut self, slot: Slot, letter: Letter, cx: &mut Context<Self>) {
        if letter.is_blank() {
            return self.leave_letter(slot, letter, None, cx);
        }
        let account = letter.account.clone();
        let work = move |dispatch: &Dispatch| slot.save(dispatch, &letter);
        self.write_down(work, cx, |session, id, cx| {
            if let Some(id) = id {
                session.discard_draft(id, account, cx);
            }
        });
    }

    /// Looks for an unfinished answer to one of these messages that no other
    /// editor shows and that does not go out by itself.
    pub fn find_answer(
        &self,
        messages: Vec<MessageKey>,
        cx: &mut Context<Self>,
        found: impl FnOnce(Option<FoundAnswer>, &mut App) + 'static,
    ) {
        let in_composer = self.writing.in_composer;
        let work = move |dispatch: &Dispatch| {
            for key in messages.iter().rev() {
                let id = dispatch.drafts.answering(key)?;
                let id = id.filter(|id| Some(*id) != in_composer);
                let Some(id) = id else {
                    continue;
                };
                match dispatch.letter_of(id)? {
                    Some(letter) if leaves_soon(&letter) => {}
                    Some(letter) => return Ok(Some(Unfinished::Stopped(letter.id))),
                    None => {
                        return Ok(dispatch
                            .drafts
                            .open(id)?
                            .map(Box::new)
                            .map(Unfinished::Draft));
                    }
                }
            }
            Ok(None)
        };
        self.write_down(work, cx, |_, answer, cx| {
            let answer = answer.flatten().map(|answer| match answer {
                Unfinished::Stopped(letter) => FoundAnswer::Stopped(letter),
                Unfinished::Draft(draft) => {
                    let id = draft.id;
                    let letter = Letter::from_stored(*draft);
                    let slot = Slot::of(id, letter.files.clone());
                    FoundAnswer::Draft(Box::new(letter), slot)
                }
            });
            cx.defer(move |cx| found(answer, cx));
        });
    }

    /// Lets go of a draft that was opened and is not shown after all.
    pub fn close_draft(&self, slot: &Slot) {
        if let Some(id) = slot.id() {
            self.services.dispatch.drafts.close(id);
        }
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
