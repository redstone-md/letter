//! Letters that are being written: saved while somebody types, sent through the
//! outbox, brought back by undo.

mod case_end;
mod keeper;
mod letter;
mod opening;
mod outbox;
mod senders;
mod sending;
mod storing;

use letter_mail::{Correspondent, DraftId, Outgoing, OutgoingId, OutgoingState, StoredDraft};

pub use case_end::{AfterSending, CaseEnd};
pub use keeper::DraftKeeper;
pub use letter::{Letter, LetterFile};
pub use outbox::{WayOut, words_of_refusal};
pub use storing::Slot;

/// `Session::writing`.
#[derive(Default)]
pub struct WritingState {
    /// A second click must not send the letter twice.
    pub sending: Option<Sending>,
    /// Letters that wait for the end of their undo time or for a server.
    on_the_way: Vec<(OutgoingId, Sending)>,
    /// What is in the outbox and not out.
    pub unsent: Vec<Outgoing>,
    /// A draft that the composer shows next. Whoever takes it closes it.
    pub to_open: Option<StoredDraft>,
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
    /// The answer to a thread, by its key.
    Answer(String),
}
