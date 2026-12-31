//! Links that confirm an address, which Letter offers as a button of its own.

use std::sync::LazyLock;

use letter_core::{Link, MessageContent};

use super::code::{any, compile};
use crate::{
    domain::{expression::Expression, organisation::is_same_owner},
    model::{facts::SenderFacts, sender::Standing},
};

/// The label is nothing but these words: "Confirm your email address".
static NAMES_ADDRESS: LazyLock<Expression> =
    LazyLock::new(|| only(&any(|words| &words.confirm_address)));

/// "Confirm", which says enough below a subject that names the address.
static CONFIRMS: LazyLock<Expression> = LazyLock::new(|| only(&any(|words| &words.confirm)));

static SUBJECT: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.confirm_address))));

fn only(words: &str) -> Expression {
    compile(&format!(r"^\W*{words}\W*$"))
}

/// The one link that confirms an address, when all of this is certain: the
/// sender is proven, it is no newsletter, the words of the link say it, and it
/// leads to the sender's own domain without a detour. Of two different links
/// neither is offered.
pub fn confirming_link<'c>(content: &'c MessageContent, sender: &SenderFacts) -> Option<&'c Link> {
    if sender.standing != Standing::Proven || content.is_bulk() {
        return None;
    }
    let (_, domain) = sender.address.rsplit_once('@')?;
    let mut confirming = content
        .alternatives
        .iter()
        .flat_map(|part| &part.links)
        .filter(|link| says_so(&link.label, &content.subject));
    let first = confirming.next()?;
    let is_one = confirming.all(|link| link.target == first.target);
    (is_one && leads_to(&first.target, domain)).then_some(first)
}

fn says_so(label: &str, subject: &str) -> bool {
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    NAMES_ADDRESS.is_match(&label) || (CONFIRMS.is_match(&label) && SUBJECT.is_match(subject))
}

fn leads_to(target: &str, domain: &str) -> bool {
    let Ok(target) = url::Url::parse(target) else {
        return false;
    };
    // "https://shop.example@evil.test/" shows a name that it does not lead to.
    let has_no_disguise = target.username().is_empty() && target.password().is_none();
    let host = target.host_str().unwrap_or_default();
    target.scheme() == "https" && has_no_disguise && is_same_owner(host, domain)
}
