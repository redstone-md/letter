//! How the mail is built.

use std::sync::LazyLock;

use letter_core::AlternativeKind;

use super::address::is_own_domain;
use crate::{
    domain::{
        demand::plain,
        expression::Expression,
        mask::link_domain,
        organisation::{domain_of, is_same_owner, registrable_or_self},
    },
    model::{evidence::Evidence, spam::SpamSign},
};

/// More letters than this are a text that goes with the pictures.
const FEW_LETTERS: usize = 200;
/// So many damaged words are no question marks.
const DAMAGED: usize = 2;

/// Addresses of the two common wallets, old and new.
static WALLET: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"\b(?:bc1[a-z0-9]{25,60}|[13][a-km-zA-HJ-NP-Z1-9]{25,34}|0x[0-9a-fA-F]{40})\b")
        .expect("constant pattern")
});
/// A question mark within a word. U+FFFD is no sign: the mistake may be ours.
static HOLE: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"\p{L}+\?\p{Ll}[\p{L}?]*").expect("constant pattern"));
/// Files that show a page of their own or run. An archive is how many firms send
/// their bills and drawings.
static OPENS: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"(?i)\.(?:s?html?|xhtml|svg|js|vbs|wsf|hta|lnk|exe|scr|iso|img)$")
        .expect("constant pattern")
});
/// Where firms and schools let their people sign in.
const SIGN_IN: [&str; 3] = ["microsoftonline.com", "windowsazure.com", "okta.com"];

/// `is_drawn_by_lot`: the address of the sender can be no abbreviation.
pub(super) fn signs(evidence: &Evidence, is_drawn_by_lot: bool) -> Vec<SpamSign> {
    let content = &evidence.content;
    let mut signs = Vec::new();
    let shows_only_pictures = shows_only_pictures(evidence);
    if shows_only_pictures {
        signs.push(SpamSign::OnlyPictures);
    }
    if !shows_only_pictures && leads_elsewhere(evidence) {
        signs.push(SpamSign::LinkElsewhere);
    }
    // Nearly every mail has a link. Only beside such an address it tells.
    if !shows_only_pictures && is_drawn_by_lot && hosts(evidence).next().is_some() {
        signs.push(SpamSign::LinkToOpen);
    }
    let texts = || {
        let parts = content.alternatives.iter().map(|part| part.text.as_str());
        parts.chain([content.subject.as_str()])
    };
    if texts().any(|text| damaged(text) >= DAMAGED) {
        signs.push(SpamSign::LostLetters);
    }
    if texts().any(|text| WALLET.is_match(text)) {
        signs.push(SpamSign::Wallet);
    }
    if content
        .attachments
        .iter()
        .any(|it| OPENS.is_match(&it.name))
    {
        signs.push(SpamSign::FileToOpen);
    }
    signs
}

fn shows_only_pictures(evidence: &Evidence) -> bool {
    let mut parts = evidence.content.alternatives.iter();
    let is_short = |text: &str| text.chars().filter(|it| it.is_alphabetic()).count() <= FEW_LETTERS;
    let html = parts.find(|part| part.kind == AlternativeKind::Html);
    html.is_some_and(|part| {
        let shows = !part.pictures.is_empty() || !evidence.content.embedded.is_empty();
        shows && !part.links.is_empty() && is_short(&part.text)
    })
}

/// All links lead to domains that are neither the sender's nor the user's nor
/// those of his server.
fn leads_elsewhere(evidence: &Evidence) -> bool {
    let content = &evidence.content;
    let sender = domain_of(&content.sender().email).unwrap_or_default();
    let answers = content.reply_to.first();
    let answers = answers
        .and_then(|it| domain_of(&it.email))
        .unwrap_or_default();
    let mut hosts = hosts(evidence).peekable();
    hosts.peek().is_some()
        && hosts.all(|host| {
            !has_same_name(&host, &sender)
                && !has_same_name(&host, &answers)
                && !SIGN_IN.contains(&host.as_str())
                && !is_same_owner(&host, &evidence.receiver.imap_host)
                && !is_own_domain(evidence, &host)
        })
}

/// Where the links of the mail lead.
fn hosts(evidence: &Evidence) -> impl Iterator<Item = String> + '_ {
    let parts = evidence.content.alternatives.iter();
    parts
        .flat_map(|part| &part.links)
        .filter_map(|link| {
            // "//shop.example/a" takes the scheme of the page it stands in.
            let target = link.target.trim().to_lowercase();
            let target = if target.starts_with("//") {
                format!("https:{target}")
            } else {
                target
            };
            target.starts_with("http").then(|| link_domain(&target))
        })
        .filter(|host| !host.is_empty())
}

/// Whether the name of the sender stands in his domain, as that of a real
/// provider does, or the domain is the user's own.
pub(super) fn is_named_by_domain(evidence: &Evidence) -> bool {
    /// Shorter words stand in a domain by chance.
    const LEAST: usize = 4;
    let sender = evidence.content.sender();
    let domain = domain_of(&sender.email).unwrap_or_default();
    let label = name_of(&domain);
    let name = plain(&sender.name);
    let mut words = name.split(|sign: char| !sign.is_alphanumeric());
    is_own_domain(evidence, &domain)
        || words.any(|word| word.len() >= LEAST && label.contains(word))
}

/// "firm" of "mail.firm.example".
fn name_of(domain: &str) -> String {
    let domain = registrable_or_self(domain);
    domain.split('.').next().unwrap_or_default().to_owned()
}

/// Many firms have their name under several endings.
fn has_same_name(host: &str, domain: &str) -> bool {
    is_same_owner(host, domain) || (!domain.is_empty() && name_of(host) == name_of(domain))
}

fn damaged(text: &str) -> usize {
    // "https://a.example/x?u=1" has a question mark within a word too.
    let words = text.split_whitespace();
    let words = words.filter(|word| !word.contains(['/', '=', '@']));
    words.filter(|word| HOLE.is_match(word)).count()
}
