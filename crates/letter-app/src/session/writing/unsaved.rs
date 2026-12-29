//! Letters whose editor closed while they could not be written down, as on a
//! full disk. They are kept in memory until that works.

use std::time::Duration;

use gpui::Context;
use rust_i18n::t;

use super::{Letter, Slot, WritingState};
use crate::{app::dispatch::Dispatch, session::Session};

/// A letter that could not be saved is tried again so soon.
const RETRY: Duration = Duration::from_secs(5);

/// See `WritingState::unsaved`.
pub struct Unsaved {
    slot: Slot,
    letter: Letter,
}

impl WritingState {
    pub fn unsaved_subjects(&self) -> Vec<String> {
        let drafts = self.unsaved.iter().map(|unsaved| &unsaved.letter.draft);
        let subjects = drafts.map(|draft| match draft.subject.trim() {
            "" => t!("mail.no_subject").into_owned(),
            subject => subject.to_owned(),
        });
        subjects.collect()
    }
}

impl Session {
    /// Keeps a letter whose editor closes, and says `words` once it is saved.
    pub(super) fn leave_letter(
        &mut self,
        slot: Slot,
        letter: Letter,
        words: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let kept = Unsaved {
            slot: slot.clone(),
            letter: letter.clone(),
        };
        let work = move |dispatch: &Dispatch| slot.leave(dispatch, &letter);
        self.write_down(work, cx, |session, account, cx| match account {
            Some(account) => {
                if let Some(account) = account {
                    session.call_for_drafts(&account);
                    session.reload(cx);
                }
                if let Some(words) = words.filter(|_| !kept.letter.is_blank()) {
                    session.inform(words, cx);
                }
            }
            None if kept.letter.is_blank() => {}
            None => session.keep_unsaved(kept, cx),
        });
    }

    pub(super) fn keep_unsaved(&mut self, letter: Unsaved, cx: &mut Context<Self>) {
        self.writing.unsaved.push(letter);
        cx.notify();
        if self.writing.unsaved.len() == 1 {
            self.save_again_soon(cx);
        }
    }

    fn save_again_soon(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RETRY).await;
            this.update(cx, Self::save_unsaved).ok();
        })
        .detach();
    }

    /// Tries the first one. The others have the same reason to wait.
    fn save_unsaved(&mut self, cx: &mut Context<Self>) {
        let Some(first) = self.writing.unsaved.first() else {
            return;
        };
        let (slot, letter) = (first.slot.clone(), first.letter.clone());
        let place = slot.clone();
        // An error was shown already, and the line at the foot stands.
        let work = move |dispatch: &Dispatch| Ok(slot.leave(dispatch, &letter).ok());
        self.write_down(work, cx, move |session, saved, cx| {
            if let Some(account) = saved.flatten() {
                let unsaved = &mut session.writing.unsaved;
                unsaved.retain(|it| !it.slot.is(&place));
                if let Some(account) = account {
                    session.call_for_drafts(&account);
                }
                session.store_works_again(cx);
                session.reload(cx);
                return session.save_unsaved(cx);
            }
            if !session.writing.unsaved.is_empty() {
                session.save_again_soon(cx);
            }
        });
    }

    /// Shows a letter that is not saved in the composer again.
    pub fn open_unsaved(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.writing.unsaved.len() {
            let Unsaved { slot, letter } = self.writing.unsaved.remove(index);
            self.writing.to_go_on = Some((letter, slot));
            self.compose(cx);
        }
    }
}
