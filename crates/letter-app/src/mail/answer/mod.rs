//! What stands below an open conversation: whom the answer goes to, its text,
//! its files, and the draft in which all of it is kept.

mod below;
mod opening;
mod view;

use std::collections::HashSet;

use gpui::{App, Context, Entity, FocusHandle, Focusable, prelude::*};
use letter_attention::CaseId;
use letter_mail::{Address, AnswerTo, MessageId};
use rust_i18n::t;

use super::{
    AttachmentTray,
    writing::{AfterLine, Remedy, Review, SenderChosen, SenderPicker, Signature},
};
use crate::{
    session::{
        Session,
        writing::{
            DraftKeeper, FollowUp, Letter, LetterFile, Prepared, Sending, Slot,
            checks::asks_somebody,
        },
    },
    shared::ui::{TextField, TextFieldEvent},
};

/// Of the box below a conversation.
pub const CONTEXT: &str = "Answer";

/// Where an answer is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Below a mail: to one person, with the mail quoted.
    Reader,
    /// Below a chat: to everybody in it, and nothing is quoted.
    Chat,
}

pub struct Answer {
    session: Entity<Session>,
    place: Place,
    text: Entity<TextField>,
    files: Entity<AttachmentTray>,
    keeper: Entity<DraftKeeper>,
    sender: Entity<SenderPicker>,
    signature: Signature,
    shows_signature: bool,
    shows_original: bool,
    after: Entity<AfterLine>,
    review: Entity<Review>,
    /// Names the conversation it belongs to.
    conversation: Option<String>,
    /// What an answer to its last mail begins with.
    prepared: Option<Prepared>,
    /// The letter without what the fields hold.
    base: Option<Letter>,
    to: AnswerTo,
    /// Mails whose pictures the user has loaded.
    pictures: HashSet<MessageId>,
    /// The open case when `prepared` was asked for.
    case: Option<CaseId>,
    /// Counts the letters that were begun here, so that the news of one does not
    /// reach the next.
    turn: u64,
    /// The composer was open, perhaps with the draft of this field.
    was_composing: bool,
}

impl Answer {
    pub fn new(session: Entity<Session>, place: Place, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| match place {
            Place::Reader => TextField::new(t!("mail.reply_placeholder"), cx)
                .multiline(false)
                .formatted(),
            Place::Chat => TextField::new(t!("chat.placeholder"), cx)
                .multiline(true)
                .formatted()
                .frameless(),
        });
        cx.subscribe(&text, |this, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Submitted => this.send(cx),
            TextFieldEvent::Changed => this.keep(cx),
        })
        .detach();
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |this, _, cx| this.keep(cx)).detach();
        let sender = cx.new(|cx| SenderPicker::new(session.clone(), true, cx));
        cx.subscribe(&sender, |this, _, _: &SenderChosen, cx| this.keep(cx))
            .detach();
        let review = cx.new(|_| Review::new(session.clone()));
        cx.subscribe(&review, |this, _, remedy: &Remedy, cx| {
            this.put_right(remedy, cx)
        })
        .detach();
        cx.observe(&review, |_, _, cx| cx.notify()).detach();
        let signature = Signature::new(cx, |this: &mut Self, cx| this.keep(cx));
        Self {
            keeper: cx.new(|cx| DraftKeeper::new(session.clone(), cx)),
            after: cx.new(|_| AfterLine::new(session.clone())),
            session,
            place,
            text,
            files,
            sender,
            signature,
            shows_signature: false,
            shows_original: false,
            review,
            conversation: None,
            prepared: None,
            base: None,
            to: AnswerTo::One,
            pictures: HashSet::new(),
            case: None,
            turn: 0,
            was_composing: false,
        }
    }

    pub fn is_ready(&self, cx: &App) -> bool {
        !self.is_empty(cx) && self.session.read(cx).writing.sending.is_none()
    }

    /// Files that are dropped near the field join its letter.
    pub fn tray(&self) -> &Entity<AttachmentTray> {
        &self.files
    }

    fn is_empty(&self, cx: &App) -> bool {
        self.files.read(cx).is_empty() && self.text.read(cx).text().trim().is_empty()
    }

    /// The letter as it stands here now.
    fn letter(&self, cx: &App) -> Option<Letter> {
        let session = self.session.read(cx);
        let sender = self.sender.read(cx).address(cx);
        let mut letter = self.base.clone()?;
        if let Some(account) = session
            .account_with(&sender)
            .and_then(|id| session.account(&id))
        {
            letter.account = account.id.clone();
            letter.draft.from = session.identity(account, &sender);
        }
        letter.draft.body = self.text.read(cx).text().trim_end().to_owned();
        if self.place == Place::Reader {
            letter.draft.signature = self.signature.own(cx);
        }
        letter.files = self.files.read(cx).files();
        Some(letter)
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        self.follow_sender(cx);
        if let Some(letter) = self.letter(cx) {
            let asks = asks_somebody(&letter);
            self.after.update(cx, |after, cx| after.set_asks(asks, cx));
            let sender = self.sender.read(cx).address(cx);
            if !letter.is_blank() {
                let looked_at = letter.clone();
                self.review
                    .update(cx, |review, cx| review.look(looked_at, sender, cx));
            }
            self.keeper
                .update(cx, |keeper, cx| keeper.touch(letter, cx));
        }
        cx.notify();
    }

    fn fill(&self, text: &str, files: Vec<LetterFile>, cx: &mut Context<Self>) {
        self.text.update(cx, |field, cx| field.set_text(text, cx));
        self.files.update(cx, |tray, cx| tray.fill(files, cx));
    }

    /// To one person, or to everybody who got the mail as well.
    pub fn address_to(&mut self, to: AnswerTo, cx: &mut Context<Self>) {
        self.to = to;
        if let (Some(prepared), Some(base)) = (&self.prepared, &mut self.base) {
            let draft = prepared.draft(to);
            base.draft.to.clone_from(&draft.to);
            base.draft.cc.clone_from(&draft.cc);
            self.keep(cx);
        }
        cx.notify();
    }

    fn put_right(&mut self, remedy: &Remedy, cx: &mut Context<Self>) {
        match remedy {
            Remedy::Attach => self.files.update(cx, AttachmentTray::choose),
            Remedy::WriteAs(address) => {
                let address = address.clone();
                self.sender
                    .update(cx, |sender, cx| sender.choose(address, cx));
            }
            Remedy::HideRecipients => {
                if let Some(base) = &mut self.base {
                    base.hide_recipients();
                }
            }
            Remedy::Replace { address, by } => {
                if let Some(base) = &mut self.base {
                    let everybody = base.draft.to.iter_mut().chain(&mut base.draft.cc);
                    for person in everybody.filter(|person| person.is(address)) {
                        *person = Address::new("", by);
                    }
                }
            }
        }
        self.keep(cx);
    }

    /// The letter left this field for good, or it stays here.
    fn hand_over(
        &mut self,
        is_gone: bool,
        turn: u64,
        (letter, slot): (Letter, Slot),
        cx: &mut Context<Self>,
    ) {
        let is_shown = self.turn == turn;
        if is_gone && is_shown {
            self.begin_next(cx);
        } else if !is_gone {
            self.keeper.update(cx, |keeper, cx| {
                if is_shown {
                    keeper.go_on(letter, slot);
                } else {
                    keeper.keep_apart(letter, slot, cx);
                }
            });
        }
    }

    pub fn send(&mut self, cx: &mut Context<Self>) {
        let letter = self.letter(cx).filter(|_| self.is_ready(cx));
        let Some(mut letter) = letter.filter(|_| self.conversation.is_some()) else {
            return;
        };
        let sender = self.sender.read(cx).address(cx);
        let may_go =
            |review: &mut Review, cx: &mut Context<Review>| review.lets_go(&letter, &sender, cx);
        if !self.review.update(cx, may_go) {
            return cx.notify();
        }
        letter.follow_up = self.after.read(cx).wish(cx).as_ref().map(FollowUp::written);
        let known = self.keeper.update(cx, |keeper, _| keeper.take());
        let slot = known.map_or_else(Slot::default, |(_, slot)| slot);
        let (kept, this) = ((letter.clone(), slot.clone()), cx.entity().downgrade());
        let turn = self.turn;
        self.session.update(cx, |session, cx| {
            let what = Sending::of(letter.answers.as_ref(), session);
            session.post(letter, slot, what, cx, move |is_posted, cx| {
                this.update(cx, |this, cx| {
                    this.hand_over(is_posted, turn, kept, cx);
                })
                .ok();
            });
        });
    }
}

impl Focusable for Answer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}
