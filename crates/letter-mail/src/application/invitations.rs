use std::sync::Arc;

use chrono::Utc;
use letter_accounts::Account;
use letter_core::{Address, CalendarMethod};

use crate::{
    domain::{
        answer::ancestry,
        draft::Draft,
        meeting::{AnswerError, MeetingAnswer, MeetingState},
        message::MessageId,
        outgoing::OutgoingMail,
    },
    infrastructure::{
        composing::{MimeComposer, Reply, invited},
        parsing::MimeParser,
        storage::MailStore,
    },
};

/// Answers invitations to meetings.
pub struct Invitations {
    store: Arc<MailStore>,
}

impl Invitations {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self { store }
    }

    /// Writes the answer to an invitation from the address that was invited.
    /// It goes to the organiser alone, who may be somebody else than the
    /// sender: show `recipients` before `PostRoom::post_mail` sends it.
    ///
    /// It needs no network and blocks for a moment.
    pub fn answer(
        &self,
        account: &Account,
        id: MessageId,
        answer: &MeetingAnswer,
    ) -> Result<OutgoingMail, AnswerError> {
        let content = self.store.content(id)?;
        let asked = content
            .calendar
            .iter()
            .find(|event| event.method == CalendarMethod::Request);
        match self.store.meeting(id)?.map(|meeting| meeting.state) {
            Some(MeetingState::Cancelled { by }) => return Err(AnswerError::Cancelled { by }),
            Some(MeetingState::Replaced { by }) => return Err(AnswerError::Replaced { by }),
            _ => {}
        }
        let organiser = asked
            .ok_or(AnswerError::NotAsked)?
            .organiser
            .clone()
            .ok_or(AnswerError::NoOrganiser)?;
        if account.identity_of(&organiser.email).is_some() {
            return Err(AnswerError::IsOrganiser);
        }
        let source = self
            .store
            .kept_source(id)?
            .ok_or(AnswerError::SourceMissing)?;
        let invitation = MimeParser
            .invitation(&source)
            .ok_or(AnswerError::NotAsked)?;
        let message = self.store.message(id)?;
        let identity = invited(account, &content);
        let reply = Reply {
            invitation: &invitation,
            identity: &identity,
            attendance: answer.attendance,
            now: Utc::now(),
        };
        let draft = Draft {
            from: Some(Address::new(&identity.name, &identity.email)),
            to: vec![organiser],
            subject: answer.subject.clone(),
            in_reply_to: Some(message.rfc_id.clone()),
            references: ancestry(&message),
            ..Draft::default()
        };
        Ok(MimeComposer.prepare_with(account, &draft, reply.beside(&answer.text)?)?)
    }
}
