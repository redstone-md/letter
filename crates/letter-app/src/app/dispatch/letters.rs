//! Drafts that go out as letters, and what is left to do for them.

use std::collections::HashSet;

use chrono::{TimeDelta, Utc};
use letter_accounts::Account;
use letter_attention::{CaseId, Ledger, PortError};
use letter_core::MessageKey;
use letter_mail::{
    Draft, DraftId, DraftStore, Filing, MailError, MimeParser, OutboxLog, Outgoing, OutgoingId,
    OutgoingState, Posting, ReadStage, SendResult,
};

use super::{Dispatch, FollowUp, Seen, SentLetter, leaving::Leaves};

/// Sent mail that is not settled yet is looked for so far back. A computer may
/// stay off for weeks right after a letter went out.
const SENT_LATELY: TimeDelta = TimeDelta::days(60);
/// A copy that is filed comes into the lists within this time.
const COPY_COMES: TimeDelta = TimeDelta::minutes(10);

/// Whether the server may have this letter although it never said so.
pub fn is_unclear(letter: &Outgoing) -> bool {
    letter.state == OutgoingState::Unclear
        || matches!(letter.result, Some(SendResult::Unclear { .. }))
}

impl Dispatch {
    /// Letters that are not out, the oldest first.
    pub fn unsent(&self) -> Result<Vec<Outgoing>, MailError> {
        Ok(self.work.unsent()?)
    }

    /// The letter of a draft that waits in the outbox.
    pub fn letter_of(&self, draft: DraftId) -> Result<Option<Outgoing>, MailError> {
        let mut unsent = self.unsent()?.into_iter();
        Ok(unsent.find(|letter| letter.content.draft == Some(draft)))
    }

    /// Stops the letter of a draft that is opened again. One that may have
    /// arrived stays in the outbox as unclear: closing the editor must not make
    /// anybody forget it. Returns the letters that are left.
    pub fn set_aside(&self, draft: DraftId) -> Result<Vec<Outgoing>, MailError> {
        match self.letter_of(draft)? {
            Some(letter) if is_unclear(&letter) => {
                if !self.work.doubt_again(letter.id)? {
                    return Err(MailError::AlreadyPosted(letter.id));
                }
                self.unsent()
            }
            _ => self.hold_back(draft),
        }
    }

    /// Takes the letter of a draft out of the outbox for good. Returns the
    /// letters that are left.
    pub fn hold_back(&self, draft: DraftId) -> Result<Vec<Outgoing>, MailError> {
        if let Some(letter) = self.letter_of(draft)?
            && self.post.recall(letter.id)?.is_none()
        {
            return Err(MailError::AlreadyPosted(letter.id));
        }
        self.unsent()
    }

    /// Hands a stored draft to the outbox and closes it. `finish` gives its
    /// text the last touch. Returns the letters that are not out as well.
    pub fn hand_over(
        &self,
        account: &Account,
        draft: DraftId,
        leaves: Leaves,
        follow_up: Option<String>,
        finish: impl FnOnce(&mut Draft),
    ) -> Result<(OutgoingId, Vec<Outgoing>), MailError> {
        let stored = self.drafts.open(draft)?;
        let stored = stored.ok_or_else(|| PortError::NotFound("the draft".into()))?;
        let mut content = stored.content;
        finish(&mut content);
        let wish = follow_up.as_deref().and_then(FollowUp::read);
        let case = wish.as_ref().and_then(FollowUp::case);
        let follow_up = match wish {
            Some(FollowUp::Close(case, None)) => {
                Some(FollowUp::Close(case, self.seen(case)?).written())
            }
            // One of another version of the program stays as it is.
            _ => follow_up,
        };
        let unclear = self.letter_of(draft)?.filter(is_unclear);
        let id = match unclear {
            // The same Message-ID, so that whoever has it already sees one.
            Some(letter) if self.post.is_unchanged(letter.id, account, &content)? => {
                let wish = follow_up.as_deref();
                self.work.set_follow_up(letter.id, wish, case)?;
                match leaves {
                    Leaves::At(moment) => self.post.release(letter.id, moment)?,
                    Leaves::Planned(plan) => self.post.plan_again(letter.id, plan)?,
                }
                letter.id
            }
            unclear => {
                let posting = Posting {
                    draft: Some(draft),
                    send_after: leaves.moment(),
                    follow_up,
                    answers_case: case.map(|case| case.0),
                    replaces_unclear: unclear.is_some(),
                };
                match leaves {
                    Leaves::At(_) => self.post.post(account, &content, posting)?,
                    Leaves::Planned(plan) => {
                        self.post.post_later(account, &content, posting, plan)?
                    }
                }
            }
        };
        self.drafts.close(draft);
        Ok((id, self.unsent()?))
    }

    /// Drops the drafts of letters that are out. Returns these letters, and
    /// those whose follow-up nobody has carried out yet: it stays with the
    /// letter until `followed_up`, so a crash repeats it.
    pub fn settle_sent(&self) -> Result<Vec<SentLetter>, MailError> {
        let now = Utc::now();
        let open: HashSet<DraftId> = self.work.drafts()?.iter().map(|it| it.id).collect();
        let mut sent = Vec::new();
        for letter in self.work.sent_since(now - SENT_LATELY)? {
            let content = &letter.content;
            let draft = content.draft.filter(|draft| open.contains(draft));
            if draft.is_none() && content.follow_up.is_none() {
                continue;
            }
            let key = match self.copy_of(&letter) {
                Ok(key) => key,
                // It is asked again with the next round.
                Err(error) => {
                    tracing::warn!(%error, "a sent letter is settled later");
                    continue;
                }
            };
            let (mut is_new, mut is_open) = (false, false);
            if let Some(draft) = draft {
                is_open = self.drafts.is_open(draft);
                let settled = if is_open {
                    // Somebody writes in it, so it becomes a letter of its own.
                    self.work.let_go_of_draft(letter.id)
                } else {
                    self.drafts.discard(draft, now)
                };
                // One that fails is tried again and must not hold up others.
                match settled {
                    Ok(()) => is_new = true,
                    Err(error) => tracing::warn!(%error, "the draft of a sent letter stays"),
                }
            }
            sent.push(SentLetter {
                id: letter.id,
                key,
                is_copy_due: letter.filing == Filing::Waiting
                    || letter.ended_at.is_none_or(|at| now - at < COPY_COMES),
                is_new,
                is_open,
                subject: letter.content.mail.subject,
                account: letter.content.account,
                follow_up: letter.content.follow_up,
            });
        }
        Ok(sent)
    }

    /// The wish of a sent letter is fulfilled, or nothing is left of it.
    pub fn followed_up(&self, letter: OutgoingId) -> Result<(), MailError> {
        Ok(self.work.followed_up(letter)?)
    }

    /// How a case stands now. `None` when it is gone.
    pub fn seen(&self, case: CaseId) -> Result<Option<Seen>, MailError> {
        let Some(case) = self.work.case(case)? else {
            return Ok(None);
        };
        let mut mails = 0;
        for key in &case.messages {
            let is_own = match self.store.ids_of(key)?.first() {
                Some(id) => self.store.message(*id)?.outgoing,
                None => false,
            };
            mails += usize::from(!is_own);
        }
        Ok(Some(Seen {
            mails,
            is_settled_by_mail: case.content.is_settled_by_mail(),
        }))
    }

    /// The copy of a sent letter among the mail here.
    fn copy_of(&self, letter: &Outgoing) -> Result<Option<MessageKey>, MailError> {
        let content = &letter.content;
        let copy = self.store.sent_as(&content.account, &content.mail.rfc_id)?;
        Ok(copy.map(|copy| copy.key))
    }

    /// What a letter says that waits in the outbox. The lists come without it.
    pub fn text_of(&self, id: OutgoingId) -> Result<Option<String>, MailError> {
        let letter = self.work.outgoing(id)?;
        let raw = letter.map(|letter| letter.content.mail.raw);
        let mail = raw.and_then(|raw| MimeParser.parse(&raw, None, ReadStage::Complete));
        Ok(mail.map(|mail| mail.body))
    }
}
