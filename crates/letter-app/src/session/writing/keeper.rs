use std::time::Duration;

use chrono::{DateTime, Utc};
use gpui::{Context, Entity, Task};

use super::{letter::Letter, storing::Slot};
use crate::{app::dispatch::ActLost, session::Session};

/// Whoever types on and on is saved as often.
const SAVING: Duration = Duration::from_secs(2);

/// Saves the letter of one editor while it is written, and when its window
/// closes or Letter quits.
pub struct DraftKeeper {
    session: Entity<Session>,
    slot: Slot,
    /// The letter as it is in the editor, when somebody changed it.
    letter: Option<Letter>,
    saving: Option<Task<()>>,
    /// The letter as the program made it, so nothing is lost with it.
    begun: Option<Letter>,
    /// For "Saved 09:14".
    pub saved_at: Option<DateTime<Utc>>,
    /// The last try to save it failed. It is tried again.
    pub has_failed: bool,
}

impl DraftKeeper {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let own = cx.weak_entity();
        session.update(cx, |session, _| session.watch_keeper(own));
        cx.on_release(|this, cx| {
            if let Some(letter) = this.letter.take() {
                let slot = std::mem::take(&mut this.slot);
                this.session.update(cx, |session, cx| {
                    session.leave_letter(slot, letter, None, cx);
                });
            }
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            this.leave(None, cx);
            let dispatch = this.session.read(cx).services.dispatch.clone();
            // The last act on the line; the program waits a moment for it.
            let done = dispatch.line.add(|| ());
            async move {
                let _too_late = done.await;
            }
        })
        .detach();
        Self {
            session,
            slot: Slot::default(),
            letter: None,
            begun: None,
            saving: None,
            saved_at: None,
            has_failed: false,
        }
    }

    /// Whether the editor shows a draft, or more than an empty page.
    pub(super) fn holds_letter(&self) -> bool {
        let is_draft = self.slot.id().is_some();
        let letter = self.letter.as_ref();
        letter.is_some_and(|letter| is_draft || !letter.is_blank())
    }

    /// The letter as long as its last words are not on the disk.
    pub(super) fn unsaved(&self) -> Option<(Slot, Letter)> {
        let letter = self.letter.as_ref()?;
        let is_waiting = self.saving.is_some() || self.has_failed;
        let is_empty = letter.is_blank() && self.slot.id().is_none();
        (is_waiting && !is_empty).then(|| (self.slot.clone(), letter.clone()))
    }

    /// The editor holds this letter now.
    pub fn touch(&mut self, letter: Letter, cx: &mut Context<Self>) {
        self.letter = Some(letter);
        self.save_soon(cx);
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.saving.is_none() {
            self.saving = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVING).await;
                this.update(cx, Self::save).ok();
            }));
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.saving = None;
        let Some(letter) = self.letter.clone() else {
            return;
        };
        if letter.is_blank() && self.slot.id().is_none() {
            return;
        }
        let (slot, saved) = (self.slot.clone(), cx.entity().downgrade());
        self.session.update(cx, |session, cx| {
            let work = move |dispatch: &_| Ok(slot.save(dispatch, &letter));
            session.write_down(work, cx, move |session, saving, cx| {
                let outcome = saving.unwrap_or_else(|| Err(ActLost.into()));
                if outcome.is_ok() {
                    session.store_works_again(cx);
                }
                let fault = outcome.err();
                let has_failed = fault.is_some();
                // An editor that is gone hands its letter over on its own.
                let is_first = saved.update(cx, |this, cx| this.note(has_failed, cx));
                if let Some(fault) = fault.filter(|_| is_first.unwrap_or_default()) {
                    session.report(fault);
                    cx.notify();
                }
            });
        });
    }

    /// Notes what came of a try. True for the first one that failed.
    fn note(&mut self, has_failed: bool, cx: &mut Context<Self>) -> bool {
        let had_failed = std::mem::replace(&mut self.has_failed, has_failed);
        if has_failed {
            self.save_soon(cx);
        } else {
            self.saved_at = Some(Utc::now());
        }
        cx.notify();
        has_failed && !had_failed
    }

    /// The editor closes or shows something else. `words` are said when there
    /// was something to keep and it is saved.
    pub fn leave(&mut self, words: Option<String>, cx: &mut Context<Self>) {
        let begun = self.begun.take();
        if let Some((letter, slot)) = self.take() {
            let is_untouched = begun.is_some_and(|begun| begun.says_the_same(&letter));
            if let Some(id) = slot.id().filter(|_| is_untouched) {
                return self
                    .session
                    .update(cx, |session, cx| session.drop_begun(id, letter.account, cx));
            }
            self.session.update(cx, |session, cx| {
                session.leave_letter(slot, letter, words, cx);
            });
        }
    }

    /// Hands the letter over with its place among the drafts. The next letter
    /// is another one.
    pub fn take(&mut self) -> Option<(Letter, Slot)> {
        self.saving = None;
        (self.saved_at, self.has_failed) = (None, false);
        self.begun = None;
        let slot = std::mem::take(&mut self.slot);
        self.letter.take().map(|letter| (letter, slot))
    }

    /// Keeps a letter that was not sent and whose editor shows another one now.
    pub fn keep_apart(&self, letter: Letter, slot: Slot, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.leave_letter(slot, letter, None, cx);
        });
    }

    /// Goes on with a letter that the program has just made of another mail. It
    /// goes when nobody changed it.
    pub fn begin(&mut self, letter: Letter, slot: Slot) {
        self.go_on(letter.clone(), slot);
        self.begun = Some(letter);
    }

    /// Goes on with a letter that was not sent, or with an opened draft.
    pub fn go_on(&mut self, letter: Letter, slot: Slot) {
        self.saving = None;
        (self.saved_at, self.has_failed) = (None, false);
        self.letter = Some(letter);
        self.slot = slot;
    }
}
