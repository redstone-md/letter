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

/// The headers that the request is made of.
const LEAVING: [&str; 2] = ["List-Unsubscribe", "List-Unsubscribe-Post"];

/// What stands behind the headers for leaving a list. The best one counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Voucher {
    /// No signature of the visible sender covers both headers.
    #[default]
    Missing,
    /// There may be one, but the DNS did not answer.
    NoAnswer,
    /// The visible sender signed both.
    Signed,
}

pub(super) fn vouch(
    output: &DkimOutput<'_>,
    message: &AuthenticatedMessage<'_>,
    keys: &Keys,
) -> Voucher {
    let Some(signature) = output.signature() else {
        return Voucher::Missing;
    };
    // A second header of the name would not be the one that was signed.
    let covers = |header: &&str| present(message, header) == 1 && signed(signature, header) > 0;
    if !LEAVING.iter().all(covers) || !is_aligned(message, signature) || output.is_atps() {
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
        && match (owner(from), owner(signature.domain())) {
            (Some(from), Some(signer)) => from == signer,
            _ => false,
        }
}

/// The part of a domain that somebody registered.
fn owner(domain: &str) -> Option<String> {
    psl::domain_str(&domain.trim_end_matches('.').to_lowercase()).map(str::to_owned)
}
