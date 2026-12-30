use letter_core::{SignatureCheck, SignatureVerdict};
use mail_auth::{
    AuthenticatedMessage, DkimOutput, DkimResult, Error,
    crypto::{Algorithm, CryptoError},
    dkim::{DkimError, Signature, VerifySignature},
    dns::ToFqdn,
};

use super::keys::Keys;

/// What the reader shows or answers to. A message has each of them once.
const SHOWN_HEADERS: [&str; 5] = ["From", "Subject", "Date", "Reply-To", "Content-Type"];

const SHORTEST_RSA_KEY: usize = 1024 / 8;

/// `None` for a signature that cannot be read: it names no domain for sure.
pub(super) fn judge(
    output: &DkimOutput<'_>,
    message: &AuthenticatedMessage<'_>,
    keys: &Keys,
) -> Option<SignatureCheck> {
    let signature = output.signature()?;
    let verdict = match output.result() {
        _ if has_added_headers(message, signature) => SignatureVerdict::Unknown,
        DkimResult::Pass => SignatureVerdict::Valid,
        // The signature itself is good; only a further permission is unknown.
        _ if output.is_atps() => SignatureVerdict::Valid,
        // A domain that still tries out its signatures asks not to be judged.
        DkimResult::Fail(error) if is_broken(error, signature) && !is_testing(signature, keys) => {
            SignatureVerdict::Invalid
        }
        DkimResult::Neutral(Error::Dkim(DkimError::BodyHashMismatch)) => SignatureVerdict::Invalid,
        // Expired, withdrawn or replaced keys, unknown methods, no answer:
        // honest old mail looks like this as well.
        _ => SignatureVerdict::Unknown,
    };
    Some(SignatureCheck {
        domain: signature.domain().to_lowercase(),
        verdict,
    })
}

fn is_broken(error: &Error, signature: &Signature) -> bool {
    match error {
        // `Library` is what a wrong Ed25519 signature gives.
        Error::Crypto(CryptoError::FailedVerification | CryptoError::Library(_)) => {
            !has_weak_key(signature)
        }
        Error::Dkim(DkimError::AuidMismatch) => true,
        _ => false,
    }
}

/// RSA keys below 1024 bits are not accepted, and the library then says that
/// the signature is wrong. It is as long as the key.
fn has_weak_key(signature: &Signature) -> bool {
    signature.a == Algorithm::RsaSha256 && signature.b.len() < SHORTEST_RSA_KEY
}

pub(super) fn is_testing(signature: &Signature, keys: &Keys) -> bool {
    keys.key(&signature.domain_key().to_fqdn())
        .is_some_and(|key| key.is_testing())
}

/// A signature covers the lowest header of a name. Somebody who sends a genuine
/// message on can put a second subject on top, and the signature stays valid.
fn has_added_headers(message: &AuthenticatedMessage<'_>, signature: &Signature) -> bool {
    SHOWN_HEADERS
        .iter()
        .any(|shown| present(message, shown) > signed(signature, shown).max(1))
}

/// How often a message bears a header.
pub(super) fn present(message: &AuthenticatedMessage<'_>, header: &str) -> usize {
    let names = message.headers().iter().map(|(name, _)| name.trim_ascii());
    names
        .filter(|name| name.eq_ignore_ascii_case(header.as_bytes()))
        .count()
}

/// How often a signature names a header.
pub(super) fn signed(signature: &Signature, header: &str) -> usize {
    let names = signature.h.iter();
    names
        .filter(|name| name.eq_ignore_ascii_case(header))
        .count()
}
