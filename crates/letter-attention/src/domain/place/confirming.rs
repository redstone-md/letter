//! Links that confirm an address, which Letter offers as a button of its own.

use std::{borrow::Cow, sync::LazyLock};

use letter_core::{Link, MessageContent};

use super::code::{any, compile};
use crate::{
    domain::{
        expression::Expression,
        mask::within,
        organisation::{is_public_domain, is_same_owner},
    },
    model::{facts::SenderFacts, sender::Standing},
};

/// The label is nothing but these words: "Confirm your email address".
static NAMES_ADDRESS: LazyLock<Expression> =
    LazyLock::new(|| only(&any(|words| &words.confirm_address)));

/// "Confirm", which says enough below a subject that names the address.
static CONFIRMS: LazyLock<Expression> = LazyLock::new(|| only(&any(|words| &words.confirm)));

/// "Confirm your e-mail for the delivery" may lead to a payment.
static PURCHASE: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.purchase))));

static SUBJECT: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.confirm_address))));

/// "Your mailbox will be closed", "unusual activity": who frightens the reader
/// into a click may be anybody who bought a domain.
static THREAT: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.threat))));

/// So many bytes of a text are read for it. A mail that confirms is short.
const READ: usize = 4000;

fn only(words: &str) -> Expression {
    compile(&format!(r"^\W*{words}\W*$"))
}

/// The one link that confirms an e-mail address, when all of this is certain: the
/// sender is proven, it is no newsletter, the words of the link say it, and it
/// leads to the sender's own domain without a detour. At a public provider
/// anybody has the "own domain". Of two different links neither is offered.
pub fn confirming_link<'c>(content: &'c MessageContent, sender: &SenderFacts) -> Option<&'c Link> {
    if sender.standing != Standing::Proven || content.is_bulk() {
        return None;
    }
    let (_, domain) = sender.address.rsplit_once('@')?;
    if is_public_domain(domain) || PURCHASE.is_match(&content.subject) {
        return None;
    }
    let mut confirming = content
        .alternatives
        .iter()
        .flat_map(|part| &part.links)
        .filter(|link| says_so(&link.label, &content.subject));
    let first = confirming.next()?;
    let is_one = confirming.all(|link| link.target == first.target);
    (is_one && leads_to(&first.target, domain) && !threatens(content)).then_some(first)
}

/// Asked last, because it reads the whole mail and hardly any mail has the link.
fn threatens(content: &MessageContent) -> bool {
    let texts = content.alternatives.iter().map(|part| part.text.as_str());
    let mut texts = std::iter::once(content.subject.as_str()).chain(texts);
    texts.any(|text| THREAT.is_match(within(text, READ)))
}

fn says_so(label: &str, subject: &str) -> bool {
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    NAMES_ADDRESS.is_match(&label) || (CONFIRMS.is_match(&label) && SUBJECT.is_match(subject))
}

/// An address within an address within an address is no honest link.
const NESTED: usize = 3;

fn leads_to(target: &str, domain: &str) -> bool {
    leads_within(target, domain, NESTED)
}

fn leads_within(target: &str, domain: &str, left: usize) -> bool {
    let Ok(target) = url::Url::parse(target) else {
        return false;
    };
    // "https://shop.example@evil.test/" shows a name that it does not lead to.
    let has_no_disguise = target.username().is_empty() && target.password().is_none();
    let host = target.host_str().unwrap_or_default();
    // "https://shop.example/go?to=https://evil.test/" sends the reader on.
    let leads_on = |part: &str| {
        names_address(part) && (left == 0 || !leads_within(&with_scheme(part), domain, left - 1))
    };
    let query = target.query_pairs();
    let has_detour = names_address(target.path())
        || target.fragment().is_some_and(leads_on)
        || query
            .into_iter()
            .any(|(name, value)| leads_on(&name) || leads_on(&value));
    target.scheme() == "https" && has_no_disguise && !has_detour && is_same_owner(host, domain)
}

/// Whether a part of an address holds another one, which may be written so that
/// only the second reading shows it.
fn names_address(part: &str) -> bool {
    let part = part.to_lowercase().replace('\\', "/");
    ["://", ":/", "%3a%2f", "%253a"]
        .iter()
        .any(|it| part.contains(it))
        || ["//", "%2f%2f"].iter().any(|it| part.starts_with(it))
}

/// "//evil.test/" takes the scheme of the page.
fn with_scheme(part: &str) -> Cow<'_, str> {
    if part.starts_with("//") {
        Cow::Owned(format!("https:{part}"))
    } else {
        Cow::Borrowed(part)
    }
}
