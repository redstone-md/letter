//! Which answer is in the field, and where it goes when another mail is opened.

use gpui::{App, Context};
use letter_attention::MessageKey;
use letter_mail::{AnswerTo, MessageId};

use super::{Answer, Place};
use crate::{
    mail::writing::Editor,
    session::{
        ModuleOutput, Session,
        writing::{FollowUp, FoundAnswer, Letter, Slot, Stuck},
    },
};

impl Answer {
    /// Another conversation is open: its unfinished answer comes back. Without
    /// one nothing holds the draft, so another editor may open it.
    pub fn follow(&mut self, conversation: Option<String>, cx: &mut Context<Self>) {
        if conversation == self.conversation {
            self.take_suggestion(cx);
            return self.catch_up(cx);
        }
        self.tools
            .keeper
            .update(cx, |keeper, cx| keeper.leave(None, cx));
        self.conversation.clone_from(&conversation);
        // The text stays while its mail fades away.
        if conversation.is_none() {
            return;
        }
        self.begin_anew(cx);
        self.look_for_draft(cx);
        self.take_suggestion(cx);
    }

    /// Another conversation: nothing is known of its last mail yet.
    fn begin_anew(&mut self, cx: &mut Context<Self>) {
        self.base = None;
        self.prepared = None;
        self.stopped = None;
        self.tools
            .sender
            .update(cx, |sender, cx| sender.reset(None, cx));
        self.begin_next(cx);
    }

    /// An empty field for an answer to the last mail from others. Whom the last
    /// one went to, and from which address, stands until that mail is read
    /// again.
    pub(super) fn begin_next(&mut self, cx: &mut Context<Self>) {
        self.tools.turn += 1;
        (self.shows_signature, self.tools.shows_original) = (false, false);
        self.to = self.usual();
        self.fill("", Vec::new(), cx);
        self.tools
            .keeper
            .update(cx, |keeper, _| drop(keeper.take()));
        self.tools
            .after
            .update(cx, |after, cx| after.reset(None, cx));
        self.tools.review.update(cx, |review, cx| review.reset(cx));
        self.tools.plan_for(None, cx);
        self.prepare(cx);
    }

    fn usual(&self) -> AnswerTo {
        match self.place {
            Place::Reader => AnswerTo::One,
            Place::Chat => AnswerTo::All,
        }
    }

    fn look_for_draft(&mut self, cx: &mut Context<Self>) {
        let messages = self.session.read(cx).open_messages();
        let keys: Vec<_> = messages.iter().map(|it| it.key.clone()).collect();
        self.looking_for = None;
        if keys.is_empty() {
            return;
        }
        let (this, conversation) = (cx.entity().downgrade(), self.conversation.clone());
        self.looking_for.clone_from(&conversation);
        let owner = self.session.clone();
        self.session.update(cx, |session, cx| {
            session.find_answer(keys, cx, move |answer, cx| {
                this.update(cx, |this, cx| {
                    if this.looking_for == conversation {
                        this.looking_for = None;
                    }
                    if std::mem::take(&mut this.is_awaited) {
                        cx.notify();
                    }
                })
                .ok();
                let Some(answer) = answer else { return };
                let (letter, slot) = match answer {
                    FoundAnswer::Draft(letter, slot) => (*letter, slot),
                    FoundAnswer::Stopped(letter) => {
                        this.update(cx, |this, cx| {
                            if this.conversation == conversation {
                                this.stopped = Some(letter);
                                cx.notify();
                            }
                        })
                        .ok();
                        return;
                    }
                };
                let is_taken = this.update(cx, |this, cx| {
                    let is_it = this.conversation == conversation && this.is_empty(cx);
                    if is_it {
                        this.go_on(letter, slot.clone(), cx);
                    }
                    is_it
                });
                if !is_taken.unwrap_or_default() {
                    owner.read(cx).close_draft(&slot);
                }
            });
        });
    }

    /// The answer to this conversation that did not go out.
    pub(super) fn stopped_answer(&self, cx: &App) -> Option<Stuck> {
        let id = self.stopped.filter(|_| self.place == Place::Reader)?;
        self.session.read(cx).held_letter(id)
    }

    /// Opens an answer that did not go out, instead of a second one beside it.
    pub fn open_stopped(&mut self, cx: &mut Context<Self>) -> bool {
        let stopped = self.stopped_answer(cx);
        let stopped = stopped.filter(|_| self.is_empty(cx));
        if let Some(letter) = &stopped {
            self.session
                .update(cx, |session, cx| session.recall(letter.id, cx));
        }
        stopped.is_some()
    }

    /// The mail that would be answered: the latest from others, else the last.
    pub(super) fn parent(&self, cx: &App) -> Option<(MessageKey, MessageId)> {
        let messages = self.session.read(cx).open_messages();
        let received = messages.iter().rfind(|message| !message.outgoing);
        let parent = received.or(messages.last())?;
        Some((parent.key.clone(), parent.id))
    }

    /// New mail came, a case was opened or closed, or the composer was, which
    /// may have held the draft of this field.
    fn catch_up(&mut self, cx: &mut Context<Self>) {
        let is_empty = self.is_empty(cx);
        let writing = &self.session.read(cx).writing;
        let is_composing = writing.in_composer.is_some();
        let was_composing = std::mem::replace(&mut self.was_composing, is_composing);
        let stopped = writing.stopped_so_far();
        let has_stopped = self.stopped_so_far != stopped;
        if has_stopped {
            self.stopped_so_far = stopped;
            self.stopped = None;
        }
        if (was_composing && !is_composing || has_stopped) && is_empty {
            self.look_for_draft(cx);
        }
        let Some(prepared) = &self.prepared else {
            return;
        };
        let parent = self.parent(cx).map(|(key, _)| key);
        let is_outdated = parent.is_some_and(|key| key != prepared.answers);
        if self.open_case(&prepared.answers, cx) != self.case || is_outdated && is_empty {
            self.prepare(cx);
        }
    }

    /// Goes on with a draft that was found.
    fn go_on(&mut self, letter: Letter, slot: Slot, cx: &mut Context<Self>) {
        let (text, files) = (letter.draft.body.clone(), letter.files.clone());
        let from = letter.draft.from.as_ref().map(|from| from.email.clone());
        let from = from.or_else(|| {
            let account = self.session.read(cx).account(&letter.account)?;
            Some(account.address.clone())
        });
        self.tools
            .sender
            .update(cx, |sender, cx| sender.reset(from, cx));
        let is_to_many = letter.draft.recipients().count() > 1;
        self.to = if is_to_many {
            AnswerTo::All
        } else {
            AnswerTo::One
        };
        self.base = Some(letter.clone());
        self.show_signature(cx);
        self.fill(&text, files, cx);
        self.tools
            .keeper
            .update(cx, |keeper, _| keeper.go_on(letter, slot));
    }

    /// Opens the letter with everything that belongs to it.
    pub fn enlarge(&mut self, cx: &mut Context<Self>) {
        let Some(mut letter) = self.letter(cx) else {
            return;
        };
        let wish = self.tools.after.read(cx).chosen_wish(cx);
        letter.plan = self.tools.plan;
        letter.follow_up = wish.as_ref().map(FollowUp::written);
        let slot = self.take_slot(cx);
        let (kept, this) = ((letter.clone(), slot.clone()), cx.entity().downgrade());
        let turn = self.tools.turn;
        self.session.update(cx, |session, cx| {
            session.open_letter(slot, letter, cx, move |is_open, cx| {
                this.update(cx, |this, cx| {
                    this.hand_over(is_open, turn, kept, cx);
                })
                .ok();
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
            self.text.update(cx, |field, cx| field.rewrite(&text, cx));
            self.session.update(cx, Session::close_module_output);
        }
    }
}
