use std::sync::Arc;

use letter_core::{SignatureCheck, SignatureVerdict};
use tokio::runtime::Handle;

use crate::{
    domain::message::PendingMessage,
    infrastructure::{signatures::SignatureVerifier, storage::MailStore},
};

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

    /// The value for `Evidence::signatures`. `None` when the message was never
    /// checked and its source is not at hand; an empty list when it carries no
    /// signature.
    ///
    /// Blocks for up to a few seconds, so it belongs on a blocking worker,
    /// where `Intake` runs. A thread that drives the runtime panics.
    pub fn of(&self, message: &PendingMessage) -> Option<Vec<SignatureCheck>> {
        let known = message.signatures.as_deref();
        let is_settled = known.is_some_and(|checks| {
            checks
                .iter()
                .all(|check| check.verdict != SignatureVerdict::Unknown)
        });
        let raw = match &message.raw {
            Some(raw) if !is_settled => raw,
            _ => return message.signatures.clone(),
        };
        let mut checks = self.runtime.block_on(self.verifier.check(raw));
        keep_known(&mut checks, known.unwrap_or_default());
        if known != Some(checks.as_slice())
            && let Err(error) = self.store.save_signatures(message.id, &checks)
        {
            tracing::warn!(%error, id = message.id.0, "a signature check was not kept");
            self.store.heed(&error);
        }
        Some(checks)
    }
}

/// What was found out once stays, when the key is gone by now.
fn keep_known(checks: &mut [SignatureCheck], known: &[SignatureCheck]) {
    // The message is the same, so its signatures stand in the same order.
    for (check, known) in checks.iter_mut().zip(known) {
        if check.verdict == SignatureVerdict::Unknown && check.domain == known.domain {
            check.verdict = known.verdict;
        }
    }
}
