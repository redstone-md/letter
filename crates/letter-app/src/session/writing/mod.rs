//! Letters that are being written: saved while somebody types, sent through the
//! outbox, brought back by undo.

mod answering;
pub mod checks;
mod follow_up;
mod formatting;
mod forwarding;
mod keeper;
mod letter;
mod opening;
mod outbox;
mod pending;
mod senders;
mod sending;
mod storing;

use letter_attention::MessageKey;
use letter_mail::{
    Correspondent, DraftId, MessageId, Outgoing, OutgoingId, OutgoingState, StoredDraft,
};

use super::Session;
use crate::app::dispatch::SentLetter;

pub use answering::Prepared;
pub use follow_up::{AfterSending, FollowUp, Waiting};
pub use forwarding::ForwardAs;
pub use keeper::DraftKeeper;
pub use letter::{Letter, LetterFile};
pub use outbox::{WayOut, words_of_refusal};
pub use pending::{Leaving, Pending};
pub use sending::Recallable;
pub use storing::Slot;

/// `Session::writing`.
#[derive(Default)]
pub struct WritingState {
    /// A second click must not send the letter twice.
    pub sending: Option<Sending>,
    /// A mail that is read to be passed on. A second key must not make a second
    /// draft.
    forwarding: Option<MessageId>,
    /// Letters that wait for the end of their undo time or for a server.
    on_the_way: Vec<(OutgoingId, Sending)>,
    /// The last letter while it can be taken back.
    pub recallable: Option<Recallable>,
    /// What is in the outbox and not out.
    pub unsent: Vec<Outgoing>,
    /// Letters whose follow-up waits for the first look at the cases.
    unfollowed: Vec<SentLetter>,
    /// A draft that the composer shows next. Whoever takes it closes it.
    pub to_open: Option<StoredDraft>,
    /// What was chosen for the letter of `to_open` when it was sent before.
    pub wish: Option<String>,
    /// The draft in the composer, which no other editor may open.
    pub in_composer: Option<DraftId>,
    /// People for the fields of recipients, the newest exchange first.
    pub people: Vec<Correspondent>,
}

impl WritingState {
    /// The letter of a draft while it was handed over and is not out.
    pub fn letter_of(&self, draft: DraftId) -> Option<&Outgoing> {
        let mut unsent = self.unsent.iter();
        unsent.find(|letter| letter.content.draft == Some(draft))
    }

    /// Only letters that still go out by themselves stay on their way.
    fn note(&mut self, unsent: Vec<Outgoing>) {
        self.unsent = unsent;
        let unsent = &self.unsent;
        self.on_the_way.retain(|(id, _)| {
            let letter = unsent.iter().find(|letter| letter.id == *id);
            letter.is_some_and(goes_by_itself)
        });
    }
}

/// Nobody has to decide about this letter.
pub fn goes_by_itself(letter: &Outgoing) -> bool {
    matches!(letter.state, OutgoingState::Held | OutgoingState::Sending)
}

/// Mail on its way to the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sending {
    NewMail,
    Answer {
        thread: String,
        /// The mail that is answered.
        to: MessageKey,
    },
}

impl Sending {
    /// What a letter is that answers one of the open messages, or none.
    pub fn of(answers: Option<&MessageKey>, session: &Session) -> Self {
        let mut open = session.open_messages().iter();
        let parent = answers.and_then(|key| open.find(|message| message.key == *key));
        parent.map_or(Self::NewMail, |parent| Self::Answer {
            thread: parent.thread_key.clone(),
            to: parent.key.clone(),
        })
    }
}
