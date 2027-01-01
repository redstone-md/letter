use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{SignatureCheck, SignatureVerdict};
use tokio::runtime::Handle;

use crate::{
    domain::message::{MessageId, PendingMessage},
    infrastructure::{signatures::SignatureVerifier, storage::MailStore},
};

/// Some senders put a new key in the place of the old one, and all their earlier
/// mail looks forged from then on. So only mail that has just arrived can be
/// found wrong.
const KEY_IS_OF_ITS_TIME: TimeDelta = TimeDelta::days(7);

/// The signature check on this computer, for the analysis of a message.
///
/// The answers are kept with the message. A sender withdraws a key after some
/// months, and the source of a message does not stay here, so a second look
/// would find a proven sender not confirmed any more.
///
/// It tells the DNS resolver who writes to the user. Ask it only for an
/// account with `checks_signatures`.
pub struct LocalSignatureCheck {
    store: Arc<MailStore>,
    verifier: SignatureVerifier,
    runtime: Handle,
}

impl LocalSignatureCheck {
    /// `runtime` carries the DNS queries.
    pub fn new(store: Arc<MailStore>, verifier: SignatureVerifier, runtime: Handle) -> Self {
        Self {
            store,
            verifier,
            runtime,
        }
    }

    /// Whether `of` asks the DNS for this message.
    pub fn asks(message: &PendingMessage) -> bool {
        let is_settled = message.signatures.as_ref().is_some_and(|checks| {
            checks
                .iter()
                .all(|check| check.verdict == SignatureVerdict::Valid)
        });
        message.raw.is_some() && !is_settled
    }

    /// The value for `Evidence::signatures`. `None` when the message was never
    /// checked and its source is not at hand; an empty list when it carries no
    /// signature.
    ///
    /// Blocks for up to a few seconds, so it belongs on a blocking worker,
    /// where `Intake` runs. A thread that drives the runtime panics.
    pub fn of(&self, message: &PendingMessage) -> Option<Vec<SignatureCheck>> {
        let checks = self.ask(message)?;
        self.keep_new(message, &checks);
        Some(checks)
    }

    /// `of` for one of many messages. The caller hands all answers to `keep`,
    /// which writes far less than one after another.
    pub fn ask(&self, message: &PendingMessage) -> Option<Vec<SignatureCheck>> {
        let known = message.signatures.as_deref();
        let raw = match &message.raw {
            Some(raw) if Self::asks(message) => raw,
            _ => return message.signatures.clone(),
        };
        let mut checks = self.runtime.block_on(self.verifier.check(raw));
        if !has_just_arrived(message.arrival.at) {
            accuse_nobody(&mut checks);
        }
        keep_known(&mut checks, known.unwrap_or_default());
        Some(checks)
    }

    /// `keep` for one message, unless it says the same already.
    pub fn keep_new(&self, message: &PendingMessage, checks: &[SignatureCheck]) {
        if message.signatures.as_deref() != Some(checks) {
            self.keep(&[(message.id, checks)]);
        }
    }

    /// Keeps answers with their messages. What cannot be kept is asked again.
    pub fn keep(&self, answers: &[(MessageId, &[SignatureCheck])]) {
        if let Err(error) = self.store.save_signatures(answers) {
            tracing::warn!(%error, "signature checks were not kept");
            self.store.heed(&error);
        }
    }
}

fn has_just_arrived(at: Option<DateTime<Utc>>) -> bool {
    at.is_some_and(|at| Utc::now() - at < KEY_IS_OF_ITS_TIME)
}

fn accuse_nobody(checks: &mut [SignatureCheck]) {
    for check in checks {
        if check.verdict == SignatureVerdict::Invalid {
            check.verdict = SignatureVerdict::Unknown;
        }
    }
}

/// A proof stays when the key is gone or replaced by now, and what was wrong
/// stays wrong unless it is proven after all.
fn keep_known(checks: &mut [SignatureCheck], known: &[SignatureCheck]) {
    // The message is the same, so its signatures stand in the same order.
    for (check, known) in checks.iter_mut().zip(known) {
        let is_known_better =
            known.verdict == SignatureVerdict::Valid || check.verdict == SignatureVerdict::Unknown;
        if is_known_better && check.domain == known.domain {
            check.verdict = known.verdict;
        }
    }
}
