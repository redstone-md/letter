//! Letters that are not out, where their conversation and their case stand.

use gpui::{AppContext, Context, Task};
use letter_attention::CaseId;
use letter_mail::{Outgoing, OutgoingId, OutgoingState, ReplyText, SendPlan};

use super::{FollowUp, goes_by_itself, planned};
use crate::session::Session;

/// How far an answer is that did not leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    /// It goes out without anybody.
    Soon,
    /// The same, at the time that the user chose.
    Planned(SendPlan),
    /// The user decides.
    Stuck,
    /// The server may have it.
    Unclear,
}

impl Leaving {
    pub fn of(letter: &Outgoing) -> Self {
        if let Some(plan) = planned(letter) {
            Self::Planned(plan)
        } else if goes_by_itself(letter) {
            Self::Soon
        } else if letter.state == OutgoingState::Unclear {
            Self::Unclear
        } else {
            Self::Stuck
        }
    }
}

/// A letter as the chat shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub id: OutgoingId,
    pub text: String,
}

impl Session {
    /// How far the answer to a case is, while it is not out.
    pub fn answer_to(&self, case: CaseId) -> Option<Leaving> {
        let letter = self.writing.unsent.iter().rev().find(|letter| {
            let wish = letter.content.follow_up.as_deref();
            wish.and_then(FollowUp::read).and_then(|it| it.case()) == Some(case)
        });
        letter.map(Leaving::of)
    }

    pub fn leaving(&self, id: OutgoingId) -> Option<Leaving> {
        let mut unsent = self.writing.unsent.iter();
        unsent.find(|letter| letter.id == id).map(Leaving::of)
    }

    /// Letters to exactly the people of the open chat that are not out.
    fn unsent_here(&self) -> impl Iterator<Item = &Outgoing> {
        let chat = self.mail.open_chat.as_ref().map(|open| &open.chat);
        let account = chat.and_then(|chat| self.account(&chat.account));
        self.writing.unsent.iter().filter(move |letter| {
            let (Some(chat), Some(account)) = (chat, account) else {
                return false;
            };
            let everybody = letter.content.mail.recipients.iter();
            let mut others: Vec<_> = everybody
                .filter(|email| !account.is_own(email))
                .map(|email| email.to_lowercase())
                .collect();
            others.sort_unstable();
            others.dedup();
            letter.content.account == chat.account && others.join(",") == chat.key.to_lowercase()
        })
    }

    pub fn unsent_ids_here(&self) -> Vec<OutgoingId> {
        self.unsent_here().map(|letter| letter.id).collect()
    }

    /// Reads what these letters say. They may be large.
    pub fn read_pending(&self, cx: &mut Context<Self>) -> Task<Vec<Pending>> {
        let (services, letters) = (self.services.clone(), self.unsent_ids_here());
        cx.background_spawn(async move {
            let read = |id| {
                let text = services.dispatch.text_of(id).unwrap_or_else(|error| {
                    tracing::warn!(%error, "a waiting letter could not be read");
                    None
                });
                let text = text.unwrap_or_default();
                Pending {
                    id,
                    text: ReplyText::split(&text).fresh.trim().to_owned(),
                }
            };
            letters.into_iter().map(read).collect()
        })
    }
}
