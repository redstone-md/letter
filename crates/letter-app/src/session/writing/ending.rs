//! Letters that would be lost with the program, because the disk did not take
//! them.

use gpui::{AppContext as _, ClipboardItem, Context, Task};
use rust_i18n::t;

use super::{DraftKeeper, Letter, Slot};
use crate::{
    app::{dispatch::Dispatch, presence::Wish},
    session::Session,
};

/// `Session::writing.ending`.
#[derive(Default)]
pub struct Ending {
    /// The question about these letters is on the screen.
    pub asks_about: Vec<Letter>,
    /// The user wants to end Letter without them.
    pub is_let_go: bool,
}

pub(super) fn subject_of(letter: &Letter) -> String {
    match letter.draft.subject.trim() {
        "" => t!("mail.no_subject").into_owned(),
        subject => subject.to_owned(),
    }
}

impl Ending {
    pub fn subjects(&self) -> impl Iterator<Item = String> {
        self.asks_about.iter().map(subject_of)
    }
}

impl Session {
    pub(super) fn watch_keeper(&mut self, keeper: gpui::WeakEntity<DraftKeeper>) {
        let keepers = &mut self.writing.keepers;
        keepers.retain(|keeper| keeper.upgrade().is_some());
        keepers.push(keeper);
    }

    /// Whether a letter is open somewhere, or stands only in memory.
    pub fn is_writing(&self, cx: &gpui::App) -> bool {
        let open = self.writing.keepers.iter().filter_map(|it| it.upgrade());
        let mut open = open.map(|keeper| keeper.read(cx).holds_letter());
        self.writing.in_composer.is_some()
            || !self.writing.unsaved.is_empty()
            || open.any(|holds_letter| holds_letter)
    }

    /// What is written and stands only in memory.
    fn in_memory(&self, cx: &Context<Self>) -> Vec<(Slot, Letter)> {
        let open = self.writing.keepers.iter().filter_map(|keeper| {
            let keeper = keeper.upgrade()?;
            keeper.read(cx).unsaved()
        });
        let closed = self.writing.unsaved.iter().map(|it| it.as_parts());
        closed.chain(open).collect()
    }

    /// Whether Letter may end without a look at the letters.
    pub(in crate::session) fn has_all_saved(&self, cx: &Context<Self>) -> bool {
        self.writing.ending.is_let_go || self.in_memory(cx).is_empty()
    }

    /// Tries once more to save every letter, and asks about those that would be
    /// lost. True when Letter may end.
    pub fn save_before_end(&mut self, cx: &mut Context<Self>) -> Task<bool> {
        if self.writing.ending.is_let_go {
            return Task::ready(true);
        }
        let dispatch = self.services.dispatch.clone();
        // An editor that has just closed hands its letter over on this line.
        let line = self.services.dispatch.line.add(|| ());
        cx.spawn(async move |this, cx| {
            let _ended = line.await;
            let Ok(letters) = this.update(cx, |session, cx| session.in_memory(cx)) else {
                return true;
            };
            let saving = cx.background_spawn(async move { lost(&dispatch, letters) });
            let lost = saving.await;
            let may_end = lost.is_empty();
            this.update(cx, |session, cx| {
                session.writing.ending.asks_about = lost;
                cx.notify();
            })
            .ok();
            may_end
        })
    }

    /// The user goes on with Letter.
    pub fn stay_with_letters(&mut self, cx: &mut Context<Self>) {
        self.writing.ending.asks_about.clear();
        self.stay_before_update();
        cx.notify();
    }

    pub fn copy_unsaved(&mut self, cx: &mut Context<Self>) {
        let letters = self.writing.ending.asks_about.iter();
        let texts: Vec<_> = letters
            .map(|letter| format!("{}\n\n{}", subject_of(letter), letter.draft.body))
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(texts.join("\n\n")));
        self.inform(t!("outbox.ending.copied"), cx);
    }

    /// Ends Letter, and these letters with it.
    pub fn end_without_letters(&mut self, cx: &mut Context<Self>) {
        self.writing.ending.is_let_go = true;
        self.ask_to_quit();
        cx.notify();
    }

    pub(in crate::session) fn ask_to_quit(&self) {
        if let Some(wishes) = &self.presence.wishes {
            let _closed = wishes.unbounded_send(Wish::Quit);
        }
    }
}

fn lost(dispatch: &Dispatch, letters: Vec<(Slot, Letter)>) -> Vec<Letter> {
    let mut lost = Vec::new();
    for (slot, letter) in letters {
        if let Err(error) = slot.save(dispatch, &letter) {
            tracing::warn!(%error, "a letter cannot be saved before the end");
            lost.push(letter);
        }
    }
    lost
}
