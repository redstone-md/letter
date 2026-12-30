//! Answers to invitations. They have no draft: the words are Letter's own.

use chrono::{DateTime, Utc};
use letter_accounts::Account;
use letter_attention::CaseId;
use letter_core::{CalendarMethod, MeetingNote};
use letter_mail::{
    AnswerError, Invitations, MailError, MeetingAnswer, MessageId, MimeParser, OutboxLog as _,
    OutgoingId, OutgoingMail, OutgoingState, Posting, ReadStage,
};

use super::{Dispatch, FollowUp};

/// An answer that waits in the outbox.
pub struct Answered {
    pub letter: OutgoingId,
    /// The organiser, who may be somebody else than the sender.
    pub to: String,
}

impl Dispatch {
    /// Puts the answer into the outbox. `case` is the case that is nothing but
    /// this invitation; it ends once the answer is out. An earlier answer that
    /// still waits is withdrawn.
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
        let earlier = self.waiting_answers(account, &mail)?;
        let posting = Posting {
            draft: None,
            send_after,
            follow_up,
            answers_case: case.map(|case| case.0),
            replaces_unclear: false,
        };
        let letter = self.post.post_mail(account, mail, posting)?;
        for id in earlier {
            self.post.recall(id)?;
        }
        Ok(Answered { letter, to })
    }

    /// Letters in the outbox that answer the same invitation as `mail`. One
    /// that may have arrived is not among them.
    fn waiting_answers(
        &self,
        account: &Account,
        mail: &OutgoingMail,
    ) -> Result<Vec<OutgoingId>, MailError> {
        let answered = replies(mail);
        let mut same = Vec::new();
        for letter in self.unsent()? {
            let is_waiting = matches!(letter.state, OutgoingState::Held | OutgoingState::Asking);
            let is_own = letter.content.draft.is_none() && letter.content.account == account.id;
            if !is_waiting || !is_own {
                continue;
            }
            // The list leaves the source out.
            let whole = self.work.outgoing(letter.id)?;
            let known = whole.map(|letter| replies(&letter.content.mail));
            if known
                .unwrap_or_default()
                .iter()
                .any(|it| answered.contains(it))
            {
                same.push(letter.id);
            }
        }
        Ok(same)
    }
}

/// The meetings that a letter answers, and which date of them.
fn replies(mail: &OutgoingMail) -> Vec<(String, Option<String>)> {
    let message = MimeParser.parse(&mail.raw, None, ReadStage::Complete);
    let notes = message.map(|message| message.content.meetings);
    let notes = notes.unwrap_or_default().into_iter();
    notes
        .filter(|note: &MeetingNote| note.method == CalendarMethod::Reply)
        .map(|note| (note.uid, note.occurrence))
        .collect()
}
