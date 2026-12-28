use std::{
    collections::{BTreeSet, HashMap},
    net::IpAddr,
};

use letter_core::{Hop, TraceLine};

use super::account::Account;

/// Received messages that are read before Letter trusts what it saw.
const SAMPLE: u32 = 100;
/// A server that checks senders signs nearly every message; a forger does not
/// write nearly every message.
const SHARE_PERCENT: u32 = 95;
const MOST_NAMES_PER_MESSAGE: usize = 10;
/// The longest name a server can have.
const LONGEST_NAME: usize = 253;

/// What the headers say about the server of a mailbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearntResults {
    /// The names it signs with, lowercase, sorted. Some servers use several.
    pub servers: Vec<String>,
    /// It writes neither named results nor `Received-SPF`.
    pub writes_none: bool,
}

/// Learns from the first messages under which names a mail server signs its
/// sender checks.
///
/// Feed it received mail only. Names count only down to the border server, the
/// one that took the message from outside: everything below was written by
/// others.
#[derive(Debug, Clone, Default)]
pub struct ResultServerSurvey {
    messages: u32,
    names: HashMap<String, u32>,
    with_spf: u32,
}

impl ResultServerSurvey {
    pub fn observe(&mut self, trace: &[TraceLine]) {
        if self.messages >= SAMPLE {
            return;
        }
        let Some(own_lines) = lines_of_own_servers(trace) else {
            return;
        };
        self.messages += 1;
        let names: BTreeSet<_> = own_lines
            .iter()
            .filter_map(|line| match line {
                TraceLine::Results(value) => signer(value),
                _ => None,
            })
            .take(MOST_NAMES_PER_MESSAGE)
            .collect();
        for name in names {
            *self.names.entry(name).or_default() += 1;
        }
        if own_lines
            .iter()
            .any(|line| matches!(line, TraceLine::Spf(_)))
        {
            self.with_spf += 1;
        }
    }

    /// How many messages were looked at, and the names seen in them with their
    /// number, the most frequent first. Known before `outcome` is.
    pub fn seen(&self) -> (u32, Vec<(String, u32)>) {
        let mut names: Vec<_> = self
            .names
            .iter()
            .map(|(name, count)| (name.clone(), *count))
            .collect();
        names.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(&other.0)));
        (self.messages, names)
    }

    /// `None` until enough mail was read.
    pub fn outcome(&self) -> Option<LearntResults> {
        if self.messages < SAMPLE {
            return None;
        }
        let is_regular = |count: u32| count * 100 >= self.messages * SHARE_PERCENT;
        let mut servers: Vec<_> = self
            .names
            .iter()
            .filter(|(_, count)| is_regular(**count))
            .map(|(name, _)| name.clone())
            .collect();
        servers.sort();
        Some(LearntResults {
            writes_none: servers.is_empty() && !is_regular(self.with_spf),
            servers,
        })
    }
}

impl Account {
    /// Keeps what a finished survey found out, in place of earlier findings.
    pub fn learn_results(&mut self, learnt: LearntResults) {
        self.result_servers = learnt.servers;
        self.writes_no_results = learnt.writes_none;
    }
}

/// The lines above the first `Received` below the border server. `None` for
/// mail that never came from outside, because no server checks that.
fn lines_of_own_servers(trace: &[TraceLine]) -> Option<&[TraceLine]> {
    let mut border_passed = false;
    for (index, line) in trace.iter().enumerate() {
        if let TraceLine::Received(hop) = line {
            if border_passed {
                return trace.get(..index);
            }
            border_passed = !is_internal(hop);
        }
    }
    border_passed.then_some(trace)
}

/// A line written while the message moved inside the provider.
fn is_internal(hop: &Hop) -> bool {
    let is_private = match hop.address.map(|address| address.to_canonical()) {
        Some(IpAddr::V4(address)) => {
            // 100.64.0.0/10 is shared behind the NAT of a provider.
            let is_shared = matches!(address.octets(), [100, 64..=127, ..]);
            address.is_private() || address.is_loopback() || address.is_link_local() || is_shared
        }
        Some(IpAddr::V6(address)) => {
            address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local()
        }
        None => hop.from.as_deref() == Some("localhost"),
    };
    is_private || hop.from.is_none() || hop.from == hop.by
}

/// The name before the first `;` of `Authentication-Results`. Some servers
/// leave it out and start with a result.
fn signer(results: &str) -> Option<String> {
    let name = results
        .split(';')
        .next()?
        .split_whitespace()
        .next()?
        .trim_matches('"');
    let is_name = !name.is_empty() && name.len() <= LONGEST_NAME && !name.contains(['=', '(']);
    is_name.then(|| name.to_lowercase())
}
