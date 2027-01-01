//! What stands below an open conversation: whom the answer goes to, its text,
//! its files, and the draft in which all of it is kept.

mod below;
mod opening;
mod preparing;
mod view;

use std::collections::HashSet;

use gpui::{App, Context, Entity, FocusHandle, Focusable, prelude::*};
use letter_attention::CaseId;
use letter_mail::{Address, AnswerTo, MessageId, OutgoingId};

use super::{
    AttachmentTray,
    writing::{Editor, Signature, Tools},
};
use crate::{
    session::{
        Session,
        writing::{Letter, LetterFile, Prepared},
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
    tools: Tools,
    signature: Signature,
    shows_signature: bool,
    /// Names the conversation it belongs to.
    conversation: Option<String>,
    /// The conversation whose unfinished answer is looked for now.
    looking_for: Option<String>,
    is_awaited: bool,
    /// What an answer to its last mail begins with.
    prepared: Option<Prepared>,
    /// The letter without what the fields hold.
    base: Option<Letter>,
    to: AnswerTo,
    /// Mails whose pictures the user has loaded.
    pictures: HashSet<MessageId>,
    /// The open case when `prepared` was asked for.
    case: Option<CaseId>,
    /// An answer to this conversation that did not go out.
    stopped: Option<OutgoingId>,
    /// `WritingState::stopped_so_far` at the last look.
    stopped_so_far: Vec<OutgoingId>,
    /// The composer was open, perhaps with the draft of this field.
    was_composing: bool,
}

impl Answer {
    pub fn new(session: Entity<Session>, place: Place, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| match place {
            Place::Reader => TextField::new("mail.reply_placeholder", cx)
                .multiline(false)
                .formatted(),
            Place::Chat => TextField::new("chat.placeholder", cx)
                .multiline(true)
                .formatted()
                .frameless(),
        });
        cx.subscribe(&text, |this, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Submitted => this.send(cx),
            TextFieldEvent::Changed => this.keep(cx),
        })
        .detach();
        let signature = Signature::new(cx, |this: &mut Self, cx| this.keep(cx));
        Self {
            tools: Tools::new(&session, true, cx),
            session,
            place,
            text,
            signature,
            shows_signature: false,
            conversation: None,
            looking_for: None,
            is_awaited: false,
            prepared: None,
            base: None,
            to: AnswerTo::One,
            pictures: HashSet::new(),
            case: None,
            stopped: None,
            stopped_so_far: Vec::new(),
            was_composing: false,
        }
    }

    pub fn is_ready(&self, cx: &App) -> bool {
        !self.is_empty(cx) && self.session.read(cx).writing.sending.is_none()
    }

    /// Goes on with what was typed before the field was there.
    pub fn append(&self, text: &str, cx: &mut Context<Self>) {
        if !text.is_empty() {
            self.text.update(cx, |field, cx| {
                let whole = format!("{}{text}", field.text());
                field.rewrite(&whole, cx);
            });
        }
    }

    /// False while it is not known whether an answer was begun before. Whoever
    /// asks is drawn again when it is.
    pub fn has_looked(&mut self) -> bool {
        self.is_awaited = self.looking_for.is_some();
        !self.is_awaited
    }

    /// Files that are dropped near the field join its letter.
    pub fn tray(&self) -> &Entity<AttachmentTray> {
        &self.tools.files
    }

    /// Nothing is written or attached.
    pub fn is_empty(&self, cx: &App) -> bool {
        self.tools.files.read(cx).is_empty() && self.text.read(cx).text().trim().is_empty()
    }

    /// The letter as it stands here now.
    fn letter(&self, cx: &App) -> Option<Letter> {
        let session = self.session.read(cx);
        let sender = self.tools.sender.read(cx).address(cx);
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
        letter.files = self.tools.files.read(cx).files();
        Some(letter)
    }

    fn fill(&self, text: &str, files: Vec<LetterFile>, cx: &mut Context<Self>) {
        self.text.update(cx, |field, cx| field.set_text(text, cx));
        self.tools.files.update(cx, |tray, cx| tray.fill(files, cx));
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
}

impl Editor for Answer {
    fn tools(&self) -> &Tools {
        &self.tools
    }

    fn tools_mut(&mut self) -> &mut Tools {
        &mut self.tools
    }

    fn base_mut(&mut self) -> Option<&mut Letter> {
        self.base.as_mut()
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        self.follow_sender(cx);
        if let Some(letter) = self.letter(cx) {
            let is_written = !letter.is_blank();
            self.tools.stand_by(letter, is_written, cx);
        }
        cx.notify();
    }

    fn text_field(&self) -> &Entity<TextField> {
        &self.text
    }

    fn recipients(&self, _: &App) -> Vec<Address> {
        let base = self.base.as_ref();
        base.map(|base| base.draft.to.clone()).unwrap_or_default()
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let letter = self.letter(cx).filter(|_| self.is_ready(cx));
        let Some(letter) = letter.filter(|_| self.conversation.is_some()) else {
            return;
        };
        self.post(letter, cx);
    }

    fn change_people(&mut self, change: impl FnOnce(&mut Letter), _: &mut Context<Self>) {
        self.base.as_mut().map(change);
    }

    fn begin_after(&mut self, cx: &mut Context<Self>) {
        self.begin_next(cx);
    }
}

impl Focusable for Answer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}
