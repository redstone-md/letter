//! Who sent a message and how sure that is.
//!
//! Written with two people in mind: somebody who forges headers, and an honest
//! provider whose server is set up badly. The first may never become proven;
//! the second is "not confirmed", never "failed".

mod checks;
mod header_line;
mod own_mail;
mod provider;
mod results;
mod route;
mod standing;

use std::{net::IpAddr, sync::Arc};

use letter_core::{Address, PortError};

use self::{
    checks::Checks,
    provider::Provider,
    route::Route,
    standing::{Habit, Judge, is_usually_proven},
};
use super::{
    organisation::{Identity, domain_of, identify, registrable_domain},
    relation::{Past, relation},
};
use crate::{
    model::{evidence::Evidence, facts::SenderFacts, parties::Party},
    ports::{history::History, ledger::Ledger, rules::SenderRules},
};

/// Honest mail names one address for answers.
const MOST_ANSWER_ADDRESSES: usize = 20;
const LONGEST_NAME: usize = 200;

/// The sender check of specification 5.6.
pub struct SenderCheck {
    /// Joined domains, important organisations and own hosts.
    ledger: Arc<dyn Ledger>,
}

impl SenderCheck {
    pub fn new(ledger: Arc<dyn Ledger>) -> Self {
        Self { ledger }
    }

    fn habit(identity: &Identity, domain: &str, past: &Past) -> Habit {
        if past.address.has_grown() {
            return if is_usually_proven(&past.address) {
                Habit::Proven
            } else {
                Habit::Unproven
            };
        }
        // A joined domain does not inherit the habits of the first one.
        let speaks_for_domain = match &identity.party {
            Party::Person(_) => true,
            Party::Organisation(id) => {
                registrable_domain(domain).as_deref().unwrap_or(domain) == id.as_str()
            }
        };
        if speaks_for_domain && is_usually_proven(&past.party) {
            Habit::Proven
        } else {
            Habit::Unknown
        }
    }

    fn answers_go_elsewhere(&self, evidence: &Evidence, party: &Party) -> Result<bool, PortError> {
        for address in evidence
            .content
            .reply_to
            .iter()
            .take(MOST_ANSWER_ADDRESSES)
            .filter(|address| domain_of(&address.email).is_some())
        {
            if identify(&address.email, &*self.ledger)?.party != *party {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl SenderRules for SenderCheck {
    fn check(&self, evidence: &Evidence, history: &dyn History) -> Result<SenderFacts, PortError> {
        let sender = evidence.content.sender();
        let domain = domain_of(&sender.email);
        let identity = identify(&sender.email, &*self.ledger)?;
        let past = match domain {
            Some(_) => Past::ask(evidence, &identity.party, &sender.email, history)?,
            // "No sender" is not somebody who wrote before.
            None => Past::default(),
        };

        let (provider, servers) = result_servers(evidence);
        let route = Route::of(evidence, provider, &servers);
        let checks = route
            .as_ref()
            .map(|route| Checks::collect(route, provider, &servers))
            .unwrap_or_default();
        let judgement = Judge {
            evidence,
            route: route.as_ref(),
            checks: &checks,
            domain: domain.as_deref(),
            habit: domain.as_ref().map_or(Habit::Unknown, |domain| {
                Self::habit(&identity, domain, &past)
            }),
            ledger: &*self.ledger,
        }
        .decide()?;

        let network = route.as_ref().and_then(Route::network_evidence);
        Ok(SenderFacts {
            relation: relation(evidence, &identity, &past, network),
            answers_go_elsewhere: self.answers_go_elsewhere(evidence, &identity.party)?,
            party: identity.party,
            name: visible_name(&sender),
            address: sender.email.to_lowercase(),
            standing: judgement.standing,
            proof: judgement.proof,
            is_forwarded_by_me: judgement.is_forwarded_by_me,
        })
    }
}

/// The address of the last hop for `Observation::hop`: where the message came
/// from, as the user's own server saw it. `None` when the line does not tell
/// senders apart, so that a relation by route cannot rest on it.
pub fn last_hop(evidence: &Evidence) -> Option<IpAddr> {
    let (provider, servers) = result_servers(evidence);
    Route::of(evidence, provider, &servers)?.network_evidence()
}

/// The names under which results of the user's own server may stand.
fn result_servers(evidence: &Evidence) -> (Provider, Vec<String>) {
    let provider = Provider::of(&evidence.receiver.imap_host);
    let known = provider
        .result_servers()
        .iter()
        .map(|name| (*name).to_owned());
    let learnt = evidence.receiver.result_servers.iter();
    let servers = known
        .chain(learnt.map(|name| name.trim().to_lowercase()))
        .collect();
    (provider, servers)
}

/// The name for the row. A name that pretends to be another address gives way
/// to the real one, and letters that turn or hide text are left out.
fn visible_name(sender: &Address) -> String {
    let name: String = sender
        .display_name()
        .chars()
        .filter(|letter| !letter.is_control() && !is_invisible(*letter))
        .take(LONGEST_NAME)
        .collect();
    let name = name.trim();
    if name.is_empty() || name.contains('@') && !sender.is(name) {
        sender.email.clone()
    } else {
        name.to_owned()
    }
}

/// Marks of writing direction and spaces without width.
fn is_invisible(letter: char) -> bool {
    matches!(
        letter,
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}' | '\u{feff}'
    )
}
