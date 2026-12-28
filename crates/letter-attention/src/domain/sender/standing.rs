//! Proven, not confirmed or contradicted.

use letter_core::{PortError, SignatureVerdict};

use super::{
    checks::Checks,
    own_mail::{is_forwarded, is_from_own_host},
    results::Outcome,
    route::Route,
};
use crate::{
    domain::organisation::is_same_owner,
    model::{
        evidence::Evidence,
        history::SenderHistory,
        sender::{Proof, Standing},
    },
    ports::ledger::Ledger,
};

/// How sure the visible sender is.
pub(super) struct Judgement {
    pub standing: Standing,
    pub proof: Proof,
    pub is_forwarded_by_me: bool,
}

/// What earlier mail of a sender was like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Habit {
    /// Proven as a rule.
    Proven,
    /// Enough mail of this address, and it was not proven as a rule.
    Unproven,
    Unknown,
}

/// Everything the judgement looks at.
pub(super) struct Judge<'a> {
    pub evidence: &'a Evidence,
    pub route: Option<&'a Route<'a>>,
    pub checks: &'a Checks,
    /// Of the visible sender, `None` when there is no usable one.
    pub domain: Option<&'a str>,
    pub habit: Habit,
    pub ledger: &'a dyn Ledger,
}

impl Judge<'_> {
    pub fn decide(&self) -> Result<Judgement, PortError> {
        let is_forwarded_by_me = is_forwarded(self.evidence, self.route, self.checks);
        let (standing, proof) = match self.standing()? {
            // Results about forwarded mail say how it was forwarded.
            (Standing::Contradicted, Proof::ServerResults | Proof::LocalSignature)
                if is_forwarded_by_me =>
            {
                (Standing::NotConfirmed, Proof::None)
            }
            judged => judged,
        };
        Ok(Judgement {
            standing,
            proof,
            is_forwarded_by_me,
        })
    }

    fn standing(&self) -> Result<(Standing, Proof), PortError> {
        const DISAGREES: (Standing, Proof) = (Standing::Contradicted, Proof::ServerResults);
        if self.evidence.content.from.len() > 1 {
            return Ok((Standing::Contradicted, Proof::None));
        }
        let Some(domain) = self.domain else {
            return Ok((Standing::NotConfirmed, Proof::None));
        };
        let dmarc = self.checks.dmarc();
        let judged_sender = dmarc.and_then(|check| check.domain.as_deref());
        if judged_sender.is_some_and(|judged| is_other_sender(judged, domain)) {
            return Ok(DISAGREES);
        }
        if is_from_own_host(self.evidence, self.route, domain, self.ledger)? {
            return Ok((Standing::Proven, Proof::OwnHost));
        }
        let signature = self.local_signature(domain);
        if dmarc.is_some_and(|check| check.outcome == Outcome::Fail) {
            return Ok(match signature {
                Some(LocalSignature::ValidForExactly) => (Standing::Proven, Proof::LocalSignature),
                // An honest mistake: the owner signed under a name his policy
                // does not allow, or this address never passes.
                Some(LocalSignature::Valid) => (Standing::NotConfirmed, Proof::None),
                _ if self.checks.prove(domain) || self.habit == Habit::Unproven => {
                    (Standing::NotConfirmed, Proof::None)
                }
                _ => DISAGREES,
            });
        }
        if self.checks.prove(domain) {
            return Ok((Standing::Proven, Proof::ServerResults));
        }
        Ok(match signature {
            Some(LocalSignature::ValidForExactly | LocalSignature::Valid) => {
                (Standing::Proven, Proof::LocalSignature)
            }
            _ if self.checks.contradict_themselves() => DISAGREES,
            _ if self.habit == Habit::Proven
                && self
                    .checks
                    .are_conclusive(domain, &self.evidence.content.trace) =>
            {
                DISAGREES
            }
            Some(LocalSignature::Invalid) if self.habit == Habit::Proven => {
                (Standing::Contradicted, Proof::LocalSignature)
            }
            _ => (Standing::NotConfirmed, Proof::None),
        })
    }

    /// The best signature of the visible domain that was checked here.
    fn local_signature(&self, domain: &str) -> Option<LocalSignature> {
        self.evidence
            .signatures
            .iter()
            .flatten()
            .filter(|check| is_same_owner(&check.domain, domain))
            .filter_map(|check| match check.verdict {
                SignatureVerdict::Valid if check.domain.eq_ignore_ascii_case(domain) => {
                    Some(LocalSignature::ValidForExactly)
                }
                SignatureVerdict::Valid => Some(LocalSignature::Valid),
                SignatureVerdict::Invalid => Some(LocalSignature::Invalid),
                SignatureVerdict::Unknown => None,
            })
            .max()
    }
}

/// From the weakest to the strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LocalSignature {
    Invalid,
    Valid,
    /// Signed by the visible domain itself, not by a relative. Then a failed
    /// DMARC result is a mistake of the server.
    ValidForExactly,
}

/// The server judged another From than the one Letter shows.
fn is_other_sender(judged: &str, shown: &str) -> bool {
    // One side may write an international name in its ASCII form.
    let is_international = |name: &str| !name.is_ascii() || name.contains("xn--");
    !is_international(judged) && !is_international(shown) && !is_same_owner(judged, shown)
}

/// Whether mail of a sender usually was proven. Honest providers have single
/// systems that never sign; their mail contradicts nothing.
pub(super) fn is_usually_proven(history: &SenderHistory) -> bool {
    history.proven > history.count / 2
}
