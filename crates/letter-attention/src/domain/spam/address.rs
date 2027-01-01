//! Who the mail says it is from and for.

use letter_core::{Address, MessageContent, is_public_provider};

use super::{
    letters::{self, Look},
    names,
};
use crate::{
    domain::{
        demand::plain,
        organisation::{domain_of, is_public_domain, is_same_owner, registrable_or_self},
        role,
    },
    model::{evidence::Evidence, facts::SenderFacts, sender::Standing, spam::SpamSign},
};

pub(super) fn signs(evidence: &Evidence, sender: &SenderFacts) -> Vec<SpamSign> {
    let content = &evidence.content;
    let from = &content.sender();
    let mut signs = Vec::new();
    if is_to_somebody_else(evidence, from) {
        signs.push(SpamSign::ToSomebodyElse);
    } else if is_to_nobody(evidence, from) {
        signs.push(SpamSign::ToNobody);
    }
    let is_random = match letters::look(&from.email) {
        Look::Random => true,
        // Firms have odd abbreviations, but write under their name.
        Look::Odd => !role::is_service(from),
        Look::Rare | Look::Plain => false,
    };
    if is_random && has_own_domain(from) {
        signs.push(SpamSign::RandomAddress);
    }
    // Somebody at work may want the answer at home. Under both addresses he has
    // his name; who uses the mailbox of a firm he broke into has not.
    let is_his = |it: &Address| names::bears(&it.email, &from.name);
    let is_at_home = is_his(from) && content.reply_to.iter().any(is_his);
    if sender.answers_go_elsewhere && !is_at_home {
        signs.push(SpamSign::AnswersElsewhere);
    }
    let is_forged = evidence.receiver.is_mine(&from.email) && sender.standing != Standing::Proven;
    if is_forged || poses_as_you(evidence, from) {
        signs.push(SpamSign::PosesAsYou);
    }
    signs
}

/// Chance letters, perhaps a rare name or the abbreviation of a firm. They hide no
/// pictures behind the address of somebody else.
pub(super) fn is_odd(evidence: &Evidence) -> bool {
    let from = evidence.content.sender();
    letters::look(&from.email) != Look::Plain && has_own_domain(&from)
}

/// A row of letters that is not even the abbreviation of an office.
pub(super) fn is_drawn_by_lot(evidence: &Evidence) -> bool {
    let from = evidence.content.sender();
    letters::look(&from.email) == Look::Random && has_own_domain(&from) && !role::is_service(&from)
}

/// Market places, portals and privacy services pass on the mail of people under
/// addresses they drew by lot. Nearly all of them keep a subdomain for it.
fn has_own_domain(from: &Address) -> bool {
    const RELAYS: [&str; 3] = ["duck.com", "mozmail.com", "simplelogin.com"];
    let domain = domain_of(&from.email).unwrap_or_default();
    registrable_or_self(&domain) == domain
        && !is_public_domain(&domain)
        && !RELAYS.contains(&domain.as_str())
}

/// A list, the sender's own address (Bcc) and the domain of the user name
/// somebody the mail has to do with.
fn is_to_somebody_else(evidence: &Evidence, from: &Address) -> bool {
    let content = &evidence.content;
    let mut named = content
        .to
        .iter()
        .chain(&content.cc)
        .filter_map(|it| domain_of(&it.email).map(|domain| (it, domain)))
        .peekable();
    if named.peek().is_none() {
        return false;
    }
    let receiver = &evidence.receiver;
    let sender = domain_of(&from.email).unwrap_or_default();
    let list = content.bulk.list_id.as_deref().unwrap_or_default();
    named.all(|(address, domain)| {
        let is_related = is_same_owner(&domain, &sender)
            || is_same_owner(&domain, list.trim_matches(['<', '>']))
            || receiver.forwarders.contains(&address.email.to_lowercase())
            || receiver
                .reached_under
                .contains(&address.email.to_lowercase())
            || is_passed_on(content, address);
        !is_related && !is_users(evidence, &address.email) && !is_own_domain(evidence, &domain)
    })
}

/// Also in another spelling: "ann.smith+shop@" and "annsmith@" are one mailbox
/// at the large providers.
fn is_users(evidence: &Evidence, email: &str) -> bool {
    let bare = |email: &str| {
        let email = email
            .to_lowercase()
            .replace("@googlemail.com", "@gmail.com");
        let (local, domain) = email.split_once('@')?;
        let local = local.split('+').next().unwrap_or_default();
        Some((local.replace('.', ""), domain.to_owned()))
    };
    let receiver = &evidence.receiver;
    let mut own = receiver.own_addresses.iter();
    receiver.is_mine(email) || own.any(|own| bare(&own.to_string()) == bare(email))
}

/// A server on the way delivered it to this address and sent it on to here.
fn is_passed_on(content: &MessageContent, address: &Address) -> bool {
    content.delivered_to.iter().any(|it| address.is(it))
}

/// "Recipients <sender@…>": a program sent it to a list it does not name. "To:
/// Undisclosed recipients" is what clubs and offices write, so it says nothing.
fn is_to_nobody(evidence: &Evidence, from: &Address) -> bool {
    let to = &evidence.content.to;
    let is_nameless = |it: &Address| {
        plain(&it.name) == "recipients" && (it.email.is_empty() || from.is(&it.email))
    };
    !to.is_empty() && to.iter().all(is_nameless)
}

/// The user's own address as the name of a stranger, or his domain.
fn poses_as_you(evidence: &Evidence, from: &Address) -> bool {
    let domain = domain_of(&from.email).unwrap_or_default();
    if is_own_domain(evidence, &domain) {
        return false;
    }
    let name = from.name.to_lowercase();
    let mut words = name.split(|sign: char| sign.is_whitespace() || "<>()\"',".contains(sign));
    words.any(|word| {
        let host = word.rsplit('@').next().unwrap_or_default();
        host.contains('.') && is_own_domain(evidence, host)
    })
}

/// A domain that the user has for himself.
pub(super) fn is_own_domain(evidence: &Evidence, domain: &str) -> bool {
    let own = &evidence.receiver.own_addresses;
    own.iter()
        .filter_map(|it| domain_of(&it.to_string()))
        .filter(|it| !is_public_provider(&registrable_or_self(it)))
        .any(|it| is_same_owner(&it, domain))
}

/// Anybody can have an address there.
pub(super) fn is_private(evidence: &Evidence) -> bool {
    let domain = domain_of(&evidence.content.sender().email);
    domain.is_some_and(|domain| is_public_domain(&domain))
}
