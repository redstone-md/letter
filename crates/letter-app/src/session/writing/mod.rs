//! Letters that are being written: saved while somebody types, sent through the
//! outbox, brought back by undo.

mod answering;
mod beginning;
pub mod checks;
mod ending;
mod follow_up;
mod formatting;
mod forwarding;
mod heads;
mod keeper;
mod leaving_offer;
mod letter;
mod meetings;
mod newsletters;
mod opening;
mod outbox;
mod pending;
mod planning;
mod saved_replies;
mod senders;
mod sending;
mod storing;
mod traces;
mod unsaved;

use std::collections::HashSet;

use chrono::Utc;
use gpui::{Task, WeakEntity};
use letter_attention::MessageKey;
use letter_mail::{
    Correspondent, DraftId, MessageId, Outgoing, OutgoingId, OutgoingState, SendPlan, StoredDraft,
};

use super::Session;
pub use crate::app::dispatch::{FollowUp, Waiting};
use crate::app::dispatch::{SentLetter, is_unclear};

pub use answering::Prepared;
pub use follow_up::AfterSending;
pub use forwarding::ForwardAs;
pub use keeper::DraftKeeper;
pub use leaving_offer::LeavingOffer;
pub use letter::{Letter, LetterFile};
pub use meetings::MeetingReply;
pub use newsletters::{LEAVING_TIME, is_left, wish_words};
pub use opening::FoundAnswer;
pub use outbox::{Stuck, WayOut, words_of_refusal};
pub use pending::{Leaving, Pending};
pub use planning::plan_words;
pub use saved_replies::SavedReplies;
pub use sending::{Recallable, is_leaving};
pub use storing::Slot;
pub use unsaved::Unsaved;

/// `Session::writing`.
#[derive(Default)]
pub struct WritingState {
    /// A second click must not send the letter twice.
    pub sending: Option<Sending>,
    /// A mail that is read to be passed on. A second key must not make a second
    /// draft.
    forwarding: Option<MessageId>,
    /// The draft of another program that is fetched to be written on. Whoever
    /// opens another letter meanwhile does not wait for it any more.
    pub adopting: Option<MessageId>,
    /// The draft that was made of it, until the composer has it.
    pub begun: Option<DraftId>,
    /// Letters that wait for the end of their undo time or for a server.
    on_the_way: Vec<(OutgoingId, Sending)>,
    /// The last letter while it can be taken back.
    pub recallable: Option<Recallable>,
    /// What is in the outbox and not out.
    pub unsent: Vec<Outgoing>,
    /// Draws the window when the sign of one of them has to end.
    leaving: Option<Task<()>>,
    /// Letters whose follow-up waits for the first look at the cases.
    unfollowed: Vec<SentLetter>,
    /// Letters whose follow-up is being written down, or is.
    following: HashSet<OutgoingId>,
    /// Letters whose editor is gone and that could not be written down.
    pub(super) unsaved: Vec<Unsaved>,
    /// Those of the open editors.
    keepers: Vec<WeakEntity<DraftKeeper>>,
    pub ending: ending::Ending,
    /// A draft that the composer shows next. Whoever takes it closes it.
    pub to_open: Option<StoredDraft>,
    /// A letter that is not stored and that the composer shows next.
    pub to_go_on: Option<(Letter, Slot)>,
    /// What was chosen for the letter of `to_open` when it was sent before.
    pub wish: Option<String>,
    /// The same for the time that was chosen for it.
    pub plan: Option<SendPlan>,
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

    /// Whether the server may have the letter of this draft already.
    pub fn may_have_arrived(&self, draft: DraftId) -> bool {
        self.letter_of(draft).is_some_and(is_unclear)
    }

    /// Whether a mail is read to be passed on.
    pub fn is_forwarding(&self) -> bool {
        self.forwarding.is_some()
    }

    /// The letters that wait for the user, or for their time.
    pub fn stopped_so_far(&self) -> Vec<OutgoingId> {
        let stopped = self.unsent.iter().filter(|letter| !leaves_soon(letter));
        stopped.map(|letter| letter.id).collect()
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

/// The time that the user chose for a letter which still waits for it.
pub fn planned(letter: &Outgoing) -> Option<SendPlan> {
    let plan = letter.content.plan?;
    let is_ahead = letter.state == OutgoingState::Held && plan.at > Utc::now();
    is_ahead.then_some(plan)
}

/// What of the outbox an end of Letter would hold up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    Nothing,
    /// Letters that leave in a moment, or once a server answers.
    Held,
    /// One is on its way to the server.
    Sending,
}

impl Rest {
    pub fn of(unsent: &[Outgoing]) -> Self {
        if unsent
            .iter()
            .any(|letter| letter.state == OutgoingState::Sending)
        {
            Self::Sending
        } else if unsent.iter().any(leaves_soon) {
            Self::Held
        } else {
            Self::Nothing
        }
    }
}

/// It goes out by itself, and as fast as it can.
pub fn leaves_soon(letter: &Outgoing) -> bool {
    goes_by_itself(letter) && planned(letter).is_none()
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
