//! Answers to invitations. They have no draft: the words are Letter's own.

use chrono::{DateTime, Utc};
use letter_accounts::Account;
use letter_attention::CaseId;
use letter_mail::{AnswerError, Invitations, MeetingAnswer, MessageId, OutgoingId, Posting};

use super::{Dispatch, FollowUp};

/// An answer that waits in the outbox.
pub struct Answered {
    pub letter: OutgoingId,
    /// The organiser, who may be somebody else than the sender.
    pub to: String,
}

impl Dispatch {
    /// Puts the answer into the outbox. `case` is the case that is nothing but
    /// this invitation; it ends once the answer is out.
    pub fn answer_meeting(
        &self,
        account: &Account,
        invitation: MessageId,
        answer: &MeetingAnswer,
        send_after: DateTime<Utc>,
        case: Option<CaseId>,
    ) -> Result<Answered, AnswerError> {
        let mail = Invitations::new(self.store.clone()).answer(account, invitation, answer)?;
        let follow_up = match case {
            Some(case) => Some(FollowUp::Close(case, self.seen(case)?).written()),
            None => None,
        };
        let to = mail.recipients.join(", ");
        let posting = Posting {
            draft: None,
            send_after,
            follow_up,
            answers_case: case.map(|case| case.0),
            replaces_unclear: false,
        };
        let letter = self.post.post_mail(account, mail, posting)?;
        Ok(Answered { letter, to })
    }
}
