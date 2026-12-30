//! Letters that do not go out by themselves, and what the user can do.

use std::cmp::Reverse;

use chrono::Utc;
use letter_accounts::AccountId;
use letter_mail::{Outgoing, OutgoingId, OutgoingState, Refused, SendResult, SentCopies};
use rust_i18n::t;

use super::{plan_words, planned, sending::PATIENCE};
use crate::{app::dispatch::Refusal, session::Session, shared::plural::plural};

/// One letter of the outbox that somebody has to know of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stuck {
    pub id: OutgoingId,
    pub words: String,
    pub way_out: WayOut,
    /// Its text can be opened again. An answer to an invitation has none.
    pub has_draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WayOut {
    Send,
    /// It waits for the time that the user chose.
    Planned,
    /// It may arrive twice.
    SendAgain,
    /// From the main address, because the other one was refused.
    SendAsMain(String),
    TryAgain,
    /// It is tried again without anybody.
    Wait,
}

impl Session {
    /// What needs the user first, and of that the newest first.
    pub fn stuck_letters(&self) -> Vec<Stuck> {
        let mut unsent: Vec<_> = self.writing.unsent.iter().collect();
        unsent.sort_by_key(|letter| Reverse((letter.ended_at, letter.id.0)));
        // The editor of a letter says it as well.
        let unsent = unsent.into_iter().filter(|letter| {
            let draft = letter.content.draft;
            draft.is_none() || draft != self.writing.in_composer
        });
        let mut stuck: Vec<_> = unsent.filter_map(|letter| self.stuck(letter)).collect();
        stuck.sort_by_key(|letter| letter.way_out == WayOut::Wait);
        stuck
    }

    /// What holds one letter back, also when that is only the time chosen for
    /// it.
    pub fn held_letter(&self, id: OutgoingId) -> Option<Stuck> {
        let letter = self.writing.unsent.iter().find(|letter| letter.id == id)?;
        let Some(plan) = planned(letter) else {
            return self.stuck(letter);
        };
        let (subject, time) = (subject_of(letter), plan_words(plan));
        Some(Stuck {
            id,
            words: t!("outbox.waits", subject = subject, time = time).into_owned(),
            way_out: WayOut::Planned,
            has_draft: letter.content.draft.is_some(),
        })
    }

    fn stuck(&self, letter: &Outgoing) -> Option<Stuck> {
        let content = &letter.content;
        let subject = subject_of(letter);
        let (words, way_out) = match (letter.state, &letter.result) {
            (OutgoingState::Asking, _) => {
                let words = match content.plan {
                    Some(plan) => {
                        t!(
                            "outbox.was_planned",
                            subject = subject,
                            time = plan_words(plan)
                        )
                    }
                    None => t!("outbox.asking", subject = subject),
                };
                (words, WayOut::Send)
            }
            (OutgoingState::Unclear, _) => {
                let account = self.account(&content.account);
                let keeps_record = account
                    .is_some_and(|account| SentCopies::of(account) == SentCopies::ByProvider);
                let words = if keeps_record {
                    t!("outbox.unclear", subject = subject)
                } else {
                    t!("outbox.unclear_no_record", subject = subject)
                };
                (words, WayOut::SendAgain)
            }
            (OutgoingState::Failed, Some(SendResult::Refused { what, reason })) => {
                let why = refused(what, reason);
                let words = t!("outbox.failed", subject = subject, reason = why);
                (words, self.way_out_of(what, &content.account))
            }
            (OutgoingState::Held, Some(SendResult::KeysLocked)) => (
                t!("outbox.keys_locked", subject = subject),
                WayOut::TryAgain,
            ),
            (OutgoingState::Held, Some(SendResult::NotNow { reason }))
                if content.send_after + PATIENCE < Utc::now() =>
            {
                let words = t!("outbox.not_now", subject = subject, reason = reason);
                (words, WayOut::Wait)
            }
            _ => return None,
        };
        Some(Stuck {
            id: letter.id,
            words: words.into_owned(),
            way_out,
            has_draft: content.draft.is_some(),
        })
    }

    fn way_out_of(&self, refusal: &Refused, account: &AccountId) -> WayOut {
        let main = self.account(account).map(|account| &account.address);
        match (refusal, main) {
            (Refused::Sender(refused), Some(main)) if !main.eq_ignore_ascii_case(refused) => {
                WayOut::SendAsMain(main.clone())
            }
            _ => WayOut::TryAgain,
        }
    }
}

pub(super) fn subject_of(letter: &Outgoing) -> String {
    match letter.content.mail.subject.trim() {
        "" => t!("mail.no_subject").into_owned(),
        subject => subject.to_owned(),
    }
}

fn refused(what: &Refused, reason: &str) -> String {
    match what {
        Refused::Password => t!("outbox.refused_password", reason = reason),
        Refused::Sender(address) => t!("outbox.refused_sender", address = address),
        Refused::Recipient(address) => t!("outbox.refused_recipient", address = address),
        Refused::TooLarge => t!("outbox.refused_large"),
        Refused::Account => t!("outbox.refused_account"),
        Refused::Message => return reason.to_owned(),
    }
    .into_owned()
}

/// A change that a server did not carry out for every message.
pub fn words_of_refusal(refusal: &Refusal) -> String {
    let reason = refusal.reason.as_deref().unwrap_or_default();
    let count = refusal.count;
    let refused = (count > 0).then(|| {
        if refusal.is_undo {
            t!("outbox.undo_refused", count = count, reason = reason).into_owned()
        } else {
            t!("outbox.change_refused", count = count, reason = reason).into_owned()
        }
    });
    let missed = (refusal.missed > 0).then(|| plural("outbox.undo_missed", refusal.missed.into()));
    refused
        .into_iter()
        .chain(missed)
        .collect::<Vec<_>>()
        .join(" ")
}
