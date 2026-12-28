use gpui::{App, Context, Entity, prelude::*};

use super::AttachmentTray;
use crate::{
    session::{
        ModuleOutput, Session,
        writing::{CaseEnd, DraftKeeper, Letter, LetterFile, Slot},
    },
    shared::ui::{TextField, TextFieldEvent},
};

/// What stands below an open conversation: the text of the answer, its files,
/// and the draft in which both are kept.
pub struct Answer {
    session: Entity<Session>,
    text: Entity<TextField>,
    files: Entity<AttachmentTray>,
    keeper: Entity<DraftKeeper>,
    /// Names the conversation it belongs to.
    conversation: Option<String>,
    /// What becomes of its case once the answer is out.
    pub(super) end: Option<CaseEnd>,
}

impl Answer {
    pub fn new(
        session: Entity<Session>,
        text: Entity<TextField>,
        files: Entity<AttachmentTray>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&text, |this, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Submitted => this.send(cx),
            TextFieldEvent::Changed => this.keep(cx),
        })
        .detach();
        cx.observe(&files, |this, _, cx| this.keep(cx)).detach();
        Self {
            keeper: cx.new(|cx| DraftKeeper::new(session.clone(), cx)),
            session,
            text,
            files,
            conversation: None,
            end: None,
        }
    }

    /// Another conversation is open: its unfinished answer comes back. Without
    /// one nothing holds the draft, so another editor may open it.
    pub fn follow(&mut self, conversation: Option<String>, cx: &mut Context<Self>) {
        if conversation == self.conversation {
            return self.take_suggestion(cx);
        }
        self.keeper.update(cx, |keeper, cx| keeper.leave(cx));
        self.conversation.clone_from(&conversation);
        // The text stays while its mail fades away.
        if conversation.is_none() {
            return;
        }
        self.fill("", Vec::new(), cx);
        let messages = self.session.read(cx).open_messages();
        let keys: Vec<_> = messages.iter().map(|it| it.key.clone()).collect();
        if keys.is_empty() {
            return;
        }
        let this = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.find_answer(keys, cx, move |letter, slot, session, cx| {
                let is_taken = this.update(cx, |this, cx| {
                    let is_it = this.conversation == conversation && this.is_empty(cx);
                    if is_it {
                        this.go_on(letter, slot.clone(), cx);
                    }
                    is_it
                });
                if !is_taken.unwrap_or_default() {
                    session.close_draft(&slot);
                }
            });
        });
    }

    /// Takes a text that a module wrote for this conversation.
    fn take_suggestion(&mut self, cx: &mut Context<Self>) {
        if self.conversation.is_none() {
            return;
        }
        let output = &self.session.read(cx).module_output;
        if let Some(ModuleOutput::Reply(text)) = output.clone() {
            self.text.update(cx, |field, cx| field.set_text(&text, cx));
            self.session.update(cx, Session::close_module_output);
        }
    }

    pub fn is_ready(&self, cx: &App) -> bool {
        !self.is_empty(cx) && self.session.read(cx).writing.sending.is_none()
    }

    fn is_empty(&self, cx: &App) -> bool {
        self.files.read(cx).is_empty() && self.text.read(cx).text().trim().is_empty()
    }

    fn letter(&self, cx: &App) -> Option<Letter> {
        let text = self.text.read(cx).text();
        let files = self.files.read(cx).files();
        self.session.read(cx).answer(text, files)
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        if let Some(letter) = self.letter(cx) {
            self.keeper
                .update(cx, |keeper, cx| keeper.touch(letter, cx));
        }
        cx.notify();
    }

    fn go_on(&mut self, letter: Letter, slot: Slot, cx: &mut Context<Self>) {
        let (text, files) = (letter.draft.body.clone(), letter.files.clone());
        self.keeper
            .update(cx, |keeper, _| keeper.go_on(letter, slot));
        self.fill(&text, files, cx);
    }

    fn fill(&self, text: &str, files: Vec<LetterFile>, cx: &mut Context<Self>) {
        self.text.update(cx, |field, cx| field.set_text(text, cx));
        self.files.update(cx, |tray, cx| tray.fill(files, cx));
    }

    pub fn send(&mut self, cx: &mut Context<Self>) {
        let letter = self.letter(cx).filter(|_| self.is_ready(cx));
        let Some(mut letter) = letter.filter(|_| self.conversation.is_some()) else {
            return;
        };
        letter.follow_up = self.end.map(CaseEnd::written);
        let known = self.keeper.update(cx, |keeper, _| keeper.take());
        let slot = known.map_or_else(Slot::default, |(_, slot)| slot);
        let (kept, this) = ((letter.clone(), slot.clone()), cx.entity().downgrade());
        self.session.update(cx, |session, cx| {
            let what = session.sending_answer();
            session.post(letter, slot, what, cx, move |is_posted, _, cx| {
                this.update(cx, |this, cx| {
                    if is_posted {
                        this.fill("", Vec::new(), cx);
                    } else {
                        let (letter, slot) = kept;
                        this.keeper
                            .update(cx, |keeper, _| keeper.go_on(letter, slot));
                    }
                })
                .ok();
            });
        });
    }
}
