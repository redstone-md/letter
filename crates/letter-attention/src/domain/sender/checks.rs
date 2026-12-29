//! What the user's own server found out about a message.

use letter_core::TraceLine;

use super::{
    header_line::HeaderLine,
    provider::Provider,
    results::{Check, Method, Outcome, read_results, read_spf},
    route::{MOST_LINES, Route},
};
use crate::domain::organisation::is_same_owner;

/// Honest mail has a handful of findings. More are not worth the work.
const MOST_CHECKS: usize = 100;

/// Every finding that stands where only the user's server can have written it.
#[derive(Debug, Default)]
pub(super) struct Checks(Vec<Check>);

impl Checks {
    pub fn collect(route: &Route<'_>, provider: Provider, servers: &[String]) -> Self {
        let mut found: Vec<(String, Check)> = Vec::new();
        let mut spf_lines = Vec::new();
        let above = route.above.iter().map(|line| (line, true));
        let below = route.below.iter().map(|line| (line, false));
        for (line, is_above) in above.chain(below) {
            let (TraceLine::Results(text) | TraceLine::Spf(text)) = line else {
                continue;
            };
            // Genuine lines come first. If one of them is unclear, what follows
            // may be the sender's answer to it.
            let Some(text) = HeaderLine::read(text) else {
                break;
            };
            if let TraceLine::Spf(_) = line {
                spf_lines.extend(read_spf(&text).filter(|(server, _)| {
                    // Servers remove forged results, but not forged lines of
                    // this kind. Below the border only a provider counts that
                    // is known to write its own on top.
                    is_above
                        || provider == Provider::ICloud
                            && server.as_ref().is_some_and(|name| servers.contains(name))
                }));
                continue;
            }
            let results = read_results(&text);
            if let Some((server, checks)) = results.filter(|(server, _)| servers.contains(server)) {
                // A server does not correct itself in a second header, but a
                // forger does it for a server that lets his lines pass.
                let new: Vec<(String, Check)> = checks
                    .into_iter()
                    .filter(|check| {
                        !found
                            .iter()
                            .any(|(by, first)| *by == server && first.rules_out(check, provider))
                    })
                    .take(MOST_CHECKS - found.len())
                    .map(|check| (server.clone(), check))
                    .collect();
                found.extend(new);
            }
            if provider.writes_one_header() || found.len() == MOST_CHECKS {
                break;
            }
        }
        let mut found: Vec<Check> = found.into_iter().map(|(_, check)| check).collect();
        if !found.iter().any(|check| check.method == Method::Spf) {
            found.extend(spf_lines.into_iter().map(|(_, check)| check).next());
        }
        Self(found)
    }

    /// DKIM or SPF passed for the owner of this domain.
    pub fn prove(&self, domain: &str) -> bool {
        self.dkim()
            .chain(self.spf())
            .any(|check| check.outcome == Outcome::Pass && check.is_about(domain))
    }

    pub fn dmarc(&self) -> Option<&Check> {
        self.of(Method::Dmarc).next()
    }

    /// The server says "passed" while what this rests on failed.
    pub fn contradict_themselves(&self) -> bool {
        let mut basis = self.dkim().chain(self.spf());
        self.dmarc()
            .is_some_and(|check| check.outcome == Outcome::Pass)
            && basis
                .clone()
                .any(|check| check.outcome == Outcome::Fail)
            // A pass that names no domain may be the basis.
            && !basis.any(|check| check.outcome == Outcome::Pass && check.domain.is_none())
    }

    /// The server checked everything that could have confirmed this domain.
    ///
    /// A server that skips one of the two methods, or could not finish, leaves
    /// honest mail unconfirmed that another mailbox confirms.
    pub fn are_conclusive(&self, domain: &str, trace: &[TraceLine]) -> bool {
        let is_open = |check: &Check| match check.outcome {
            Outcome::Undecided => check.domain.is_none() || check.is_about(domain),
            Outcome::Pass => check.domain.is_none(),
            Outcome::Fail | Outcome::Nothing => false,
        };
        let has_dkim = self.dkim().next().is_some() || !is_signed_by(domain, trace);
        let has_spf = self.spf().next().is_some();
        has_dkim && has_spf && !self.dkim().chain(self.spf()).any(is_open)
    }

    /// The domain of the envelope sender, whether it passed or not.
    pub fn envelope(&self) -> Option<&str> {
        self.spf().next()?.domain.as_deref()
    }

    fn dkim(&self) -> impl Iterator<Item = &Check> + Clone {
        self.of(Method::Dkim)
    }

    /// A message has one envelope sender, so the first finding counts.
    fn spf(&self) -> impl Iterator<Item = &Check> + Clone {
        self.of(Method::Spf).take(1)
    }

    fn of(&self, method: Method) -> impl Iterator<Item = &Check> + Clone {
        self.0.iter().filter(move |check| check.method == method)
    }
}

impl Check {
    /// Whether a DKIM pass in a later header cannot be from the server that
    /// wrote this. A server names all signatures in one header, and it does not
    /// find one that its DMARC check knew nothing of. A provider that writes a
    /// header for each signature corrects only what it said about the same one.
    fn rules_out(&self, later: &Self, provider: Provider) -> bool {
        let is_final = match (self.method, provider) {
            (Method::Dkim, Provider::ICloud) => match self.outcome {
                Outcome::Fail => self.domain == later.domain,
                Outcome::Nothing => self.domain.is_none(),
                Outcome::Pass | Outcome::Undecided => false,
            },
            (Method::Dkim, _) => true,
            // OpenDMARC writes its own header above the one of OpenDKIM.
            (Method::Dmarc, _) => self.outcome != Outcome::Pass,
            (Method::Spf, _) => false,
        };
        later.method == Method::Dkim && later.outcome == Outcome::Pass && is_final
    }

    fn is_about(&self, domain: &str) -> bool {
        self.domain
            .as_ref()
            .is_some_and(|checked| is_same_owner(checked, domain))
    }
}

/// Whether the message carries a signature in the name of this owner, valid or
/// not.
fn is_signed_by(domain: &str, trace: &[TraceLine]) -> bool {
    trace.iter().take(MOST_LINES).any(|line| {
        let TraceLine::Dkim(tags) = line else {
            return false;
        };
        tags.split(';')
            .filter_map(|tag| tag.split_once('='))
            // A valid signature has this tag once.
            .find(|(name, _)| name.trim() == "d")
            .is_some_and(|(_, value)| is_same_owner(value, domain))
    })
}
