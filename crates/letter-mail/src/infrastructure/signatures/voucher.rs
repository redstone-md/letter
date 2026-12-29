use letter_core::SignatureVerdict;
use mail_auth::{
    AuthenticatedMessage, DkimOutput,
    dkim::{Signature, VerifySignature},
    dns::ToFqdn,
};

use super::{
    keys::Keys,
    needs_key,
    verdict::{is_testing, judge, present, signed},
};
use crate::domain::registered::registered;

/// The headers that the request is made of.
const REQUEST: &[&str] = &["List-Unsubscribe", "List-Unsubscribe-Post"];
/// The one that names an address for a letter.
const LETTER: &[&str] = &["List-Unsubscribe"];

/// What stands behind the two ways that Letter can take by itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Vouchers {
    /// For the one-click request, as RFC 8058 wants it.
    pub request: Voucher,
    /// For the address of a letter.
    pub letter: Voucher,
}

impl Vouchers {
    pub(super) fn of(
        outputs: &[DkimOutput<'_>],
        message: &AuthenticatedMessage<'_>,
        keys: &Keys,
    ) -> Self {
        let best = |headers: &[&str]| {
            let vouchers = outputs
                .iter()
                .map(|output| vouch(output, message, keys, headers));
            vouchers.max().unwrap_or_default()
        };
        Self {
            request: best(REQUEST),
            letter: best(LETTER),
        }
    }
}

/// What stands behind some headers. The best signature counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Voucher {
    /// No signature of the visible sender covers the headers.
    #[default]
    Missing,
    /// There may be one, but the DNS did not answer.
    NoAnswer,
    /// The visible sender signed them.
    Signed,
}

fn vouch(
    output: &DkimOutput<'_>,
    message: &AuthenticatedMessage<'_>,
    keys: &Keys,
    headers: &[&str],
) -> Voucher {
    let Some(signature) = output.signature() else {
        return Voucher::Missing;
    };
    // A second header of the name would not be the one that was signed.
    let covers = |header: &&str| present(message, header) == 1 && signed(signature, header) > 0;
    if !headers.iter().all(covers) || !is_aligned(message, signature) || output.is_atps() {
        return Voucher::Missing;
    }
    if needs_key(output) && keys.key(&signature.domain_key().to_fqdn()).is_none() {
        return Voucher::NoAnswer;
    }
    let is_valid =
        judge(output, message, keys).is_some_and(|check| check.verdict == SignatureVerdict::Valid);
    // A signature that is only tried out counts as none.
    if is_valid && !is_testing(signature, keys) {
        Voucher::Signed
    } else {
        Voucher::Missing
    }
}

/// Whether the owner of the domain in From signed. With several senders nobody
/// knows which one the user means.
fn is_aligned(message: &AuthenticatedMessage<'_>, signature: &Signature) -> bool {
    let [from] = message.from_addresses() else {
        return false;
    };
    let from = from.rsplit_once('@').map_or("", |(_, domain)| domain);
    present(message, "From") == 1
        && match (registered(from), registered(signature.domain())) {
            (Some(from), Some(signer)) => from == signer,
            _ => false,
        }
}
