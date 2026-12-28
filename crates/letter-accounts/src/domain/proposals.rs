use std::collections::{BTreeSet, HashMap};

use letter_core::{Address, MessageContent};

use super::account::{Account, is_address};

/// One stranger with a wrong header must not look like an address of the
/// owner.
const DELIVERIES_NEEDED: u32 = 3;
/// A mailbox that receives a whole domain sees a new address with every spam.
/// Rare ones make room, so that these cannot hide the addresses in use.
const MOST_CANDIDATES: usize = 2_000;
/// More delivery headers than this are not honest.
const MOST_PER_MESSAGE: usize = 10;
/// The longest address that mail servers accept.
const LONGEST: usize = 254;

/// An address that is probably the owner's. It counts only once confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressProposal {
    /// Lowercase.
    pub email: String,
    /// Messages that reached the mailbox under this address.
    pub delivered: u32,
    /// Messages the owner sent from it.
    pub sent: u32,
}

/// Finds addresses of the owner in the headers of one mailbox.
#[derive(Debug, Clone, Default)]
pub struct AddressProposals {
    /// Deliveries and sent messages.
    seen: HashMap<String, (u32, u32)>,
}

impl AddressProposals {
    /// Notes under which addresses a received message arrived. `To` counts
    /// only when it names one person: otherwise the others would be proposed.
    pub fn observe_received(&mut self, content: &MessageContent) {
        if content.flagged_as_spam {
            return;
        }
        let only_recipient = match (content.to.as_slice(), content.cc.as_slice()) {
            ([one], []) if content.bulk.list_id.is_none() => {
                let is_sender = content.from.iter().any(|from| from.is(&one.email));
                (!is_sender).then_some(one.email.as_str())
            }
            _ => None,
        };
        let found = content
            .delivered_to
            .iter()
            .take(MOST_PER_MESSAGE)
            .map(String::as_str)
            .chain(only_recipient);
        for email in addresses(found) {
            self.tally(email, 1, 0);
        }
    }

    /// Notes the sender of a message from the folder of sent mail.
    pub fn observe_sent(&mut self, content: &MessageContent) {
        let senders = content.from.iter().take(MOST_PER_MESSAGE);
        for email in addresses(senders.map(|Address { email, .. }| email.as_str())) {
            self.tally(email, 0, 1);
        }
    }

    /// What to ask the owner about `account`, most used first. Addresses of
    /// `all` accounts and declined ones are left out.
    pub fn for_account(&self, account: &Account, all: &[Account]) -> Vec<AddressProposal> {
        let mut proposals: Vec<_> = self
            .seen
            .iter()
            .filter(|(_, (delivered, sent))| is_used(*delivered, *sent))
            .filter(|(email, _)| {
                !account.is_own(email)
                    && !account.declined_addresses.contains(email)
                    && !all.iter().any(|other| other.is_own(email))
            })
            .map(|(email, (delivered, sent))| AddressProposal {
                email: email.clone(),
                delivered: *delivered,
                sent: *sent,
            })
            .collect();
        proposals.sort_by(|a, b| {
            let uses =
                |proposal: &AddressProposal| proposal.delivered.saturating_add(proposal.sent);
            uses(b).cmp(&uses(a)).then_with(|| a.email.cmp(&b.email))
        });
        proposals
    }

    fn tally(&mut self, email: String, delivered: u32, sent: u32) {
        if self.seen.len() >= MOST_CANDIDATES && !self.seen.contains_key(&email) {
            self.seen
                .retain(|_, (delivered, sent)| is_used(*delivered, *sent));
            // The owner does not send from thousands of addresses.
            if self.seen.len() >= MOST_CANDIDATES && sent == 0 {
                return;
            }
        }
        let counts = self.seen.entry(email).or_default();
        counts.0 = counts.0.saturating_add(delivered);
        counts.1 = counts.1.saturating_add(sent);
    }
}

fn is_used(delivered: u32, sent: u32) -> bool {
    sent > 0 || delivered >= DELIVERIES_NEEDED
}

/// Each valid address once, however often the headers repeat it.
fn addresses<'a>(found: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    found
        .map(str::trim)
        .filter(|email| email.len() <= LONGEST)
        .map(str::to_lowercase)
        .filter(|email| is_address(email))
        .collect()
}
