use std::time::Duration;

use chrono::{DateTime, Utc};
use gpui::{Context, Entity, Task};

use super::{letter::Letter, storing::Slot};
use crate::session::Session;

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
    /// For "Saved 09:14".
    pub saved_at: Option<DateTime<Utc>>,
}

impl DraftKeeper {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            if let Some(letter) = this.letter.take() {
                let slot = std::mem::take(&mut this.slot);
                this.session.update(cx, |session, cx| {
                    session.leave_letter(slot, letter, cx);
                });
            }
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            this.leave(cx);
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
            saving: None,
            saved_at: None,
        }
    }

    /// The editor holds this letter now.
    pub fn touch(&mut self, letter: Letter, cx: &mut Context<Self>) {
        self.letter = Some(letter);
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
            let work = move |dispatch: &_| slot.save(dispatch, &letter);
            session.write_down(work, cx, move |_, id, cx| {
                if id.is_some() {
                    saved
                        .update(cx, |this, cx| {
                            this.saved_at = Some(Utc::now());
                            cx.notify();
                        })
                        .ok();
                }
            });
        });
    }

    /// The editor closes or shows something else. True when there is something
    /// to keep.
    pub fn leave(&mut self, cx: &mut Context<Self>) -> bool {
        let slot = self.take();
        let Some((letter, slot)) = slot else {
            return false;
        };
        let is_kept = !letter.is_blank();
        self.session.update(cx, |session, cx| {
            session.leave_letter(slot, letter, cx);
        });
        is_kept
    }

    /// Hands the letter over with its place among the drafts. The next letter
    /// is another one.
    pub fn take(&mut self) -> Option<(Letter, Slot)> {
        self.saving = None;
        self.saved_at = None;
        let slot = std::mem::take(&mut self.slot);
        self.letter.take().map(|letter| (letter, slot))
    }

    /// Keeps a letter that was not sent and whose editor shows another one now.
    pub fn keep_apart(&self, letter: Letter, slot: Slot, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.leave_letter(slot, letter, cx);
        });
    }

    /// Goes on with a letter that was not sent, or with an opened draft.
    pub fn go_on(&mut self, letter: Letter, slot: Slot) {
        self.saving = None;
        self.saved_at = None;
        self.letter = Some(letter);
        self.slot = slot;
    }
}
