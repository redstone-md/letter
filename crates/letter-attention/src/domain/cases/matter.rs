//! What a reminder is about, in words that are the same at each of its stages:
//! "expires in 30 days", "expires tomorrow" and "has expired" of one domain.

use std::{collections::BTreeSet, sync::LazyLock};

use letter_core::SectionKind;
use regex::Regex;

use super::title;
use crate::{
    domain::{
        organisation::registrable_or_self,
        phrase,
        structure::{fault, host_names},
    },
    model::{
        evidence::Evidence,
        facts::Facts,
        finding::{Loss, What},
        parties::Party,
        sender::Standing,
    },
};

/// Nobody reminds of more things in one mail. A longer text or list is not
/// compared, so its mail keeps a case of its own.
const MAX_THINGS: usize = 40;
const MAX_TEXT: usize = 32 * 1024;

/// "Project birch-shop", "project "Atlas"", "project birch will be paused".
static PROJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?i)\b(?:project|projekt|projet|proyecto|progetto|projeto|проект|проєкт)[:\s]+(?:"#,
        r#"["'«„“‘`]([^"'»”“’`\n]{1,80})["'»”“’`]"#,
        r"|([\p{L}\d]+(?:[-_.][\p{L}\d]+)+)",
        r"|([\p{L}\d]*\d[\p{L}\d]*)\b",
        r"|([\p{L}]{2,40})\s+(?:is|will|has|was)\b)",
    ))
    .expect("constant pattern")
});
/// Words that stand where a name would, in "the project owner will ...".
const NO_NAMES: [&str; 14] = [
    "and",
    "dashboard",
    "data",
    "database",
    "it",
    "owner",
    "page",
    "plan",
    "site",
    "team",
    "that",
    "this",
    "which",
    "you",
];
static INVOICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:invoice|bill|rechnung|facture|factura|fattura|fatura|faktur[aęy]|számla|счёт|счет",
        r"|рахунок)[\s:]*(?:number|nummer|num[ée]ro|n[úu]mero|no|nr|č|№|n[º°])?[\s.:#№]*",
        r"([\p{L}]{0,6}[-/]?\d[\p{L}\d/-]{2,30})",
    ))
    .expect("constant pattern")
});
/// A certificate for a domain ends on its own day, and so does the hosting.
static PRODUCTS: LazyLock<[(&str, Regex); 5]> = LazyLock::new(|| {
    [
        (
            "certificate",
            r"(?i)certifi|zertifi|сертифи|\b(?:ssl|tls)\b",
        ),
        ("hosting", r"(?i)hosting|хостинг"),
        ("mailbox", r"(?i)mailbox|postfach|почтов|поштов"),
        ("server", r"(?i)\bserver|\bvps\b|сервер"),
        ("transfer", r"(?i)\btransfer|\bumzug|перенос"),
    ]
    .map(|(name, words)| (name, Regex::new(words).expect("constant pattern")))
});

/// `None` when the mail is no reminder, or does not say what it is about.
pub(super) fn matter(evidence: &Evidence, facts: &Facts) -> Option<String> {
    let is_reminder = facts.sender.standing == Standing::Proven
        && matches!(facts.sender.party, Party::Organisation(_))
        && facts.answers.is_none()
        && facts.gaps.is_empty();
    if !is_reminder {
        return None;
    }
    let content = &evidence.content;
    let newest = |part: &letter_core::Alternative| -> String {
        let pieces = part.pieces(SectionKind::Newest).map(|(_, text)| text);
        pieces.collect::<Vec<_>>().join("\n")
    };
    let text = content.alternatives.iter().map(newest);
    let text = text.into_iter().find(|text| !text.trim().is_empty());
    let text = format!("{}\n{}", content.subject, text.unwrap_or_default());
    if text.len() > MAX_TEXT {
        return None;
    }
    let things = things(&text, &facts.sender.address);
    let kind = kind(
        evidence,
        facts,
        things.iter().any(|it| it.starts_with("invoice ")),
    )?;
    if things.is_empty() || things.len() > MAX_THINGS {
        return None;
    }
    let products = products(evidence, facts);
    let parts = std::iter::once(kind).chain(products).chain(things);
    Some(parts.collect::<Vec<_>>().join("; "))
}

fn things(text: &str, sender: &str) -> BTreeSet<String> {
    let own = |host: &str| registrable_or_self(host);
    let sender = own(sender.rsplit('@').next().unwrap_or_default());
    let domains = host_names(text)
        .map(|host| host.trim_start_matches("www.").to_owned())
        .filter(|host| own(host) != sender)
        .map(|host| format!("domain {host}"));
    let projects = PROJECT.captures_iter(text).filter_map(|found| {
        let name = found.iter().skip(1).flatten().next()?.as_str().trim();
        let name = name.to_lowercase();
        (!NO_NAMES.contains(&name.as_str())).then(|| format!("project {name}"))
    });
    let invoices = INVOICE.captures_iter(text).filter_map(|found| {
        let number = found.get(1)?.as_str().to_lowercase();
        Some(format!("invoice {number}"))
    });
    domains.chain(projects).chain(invoices).collect()
}

/// Which trouble it is. A domain that expires and one that is locked because
/// its owner did not confirm his address are two, whatever they have in common.
fn kind(evidence: &Evidence, facts: &Facts, has_invoice: bool) -> Option<String> {
    let counted = || facts.text.findings.iter().filter(|found| found.counts);
    let losses = || {
        counted().filter_map(|found| match found.what {
            What::Loss(loss) => Some(loss),
            _ => None,
        })
    };
    let has_date = counted().any(|found| matches!(found.what, What::Deadline(_)));
    let title = title(&evidence.content);
    if losses().any(|loss| matches!(loss, Loss::Abuse | Loss::Legal | Loss::Fault))
        || fault(&title).is_some()
    {
        return None;
    }
    if losses().any(|loss| loss == Loss::Expires) {
        return Some("expiry".into());
    }
    if has_invoice || losses().any(|loss| matches!(loss, Loss::Overdue | Loss::PaymentFailed)) {
        return (has_date || losses().next().is_some()).then(|| "payment".into());
    }
    // There are many reasons for a lock. Under one title it is one.
    let title = title.to_lowercase();
    let title = title.split(|sign: char| !sign.is_alphabetic());
    let title: Vec<_> = title.filter(|word| !word.is_empty()).collect();
    losses()
        .next()
        .map(|_| format!("lock: {}", title.join(" ")))
}

/// The kinds of service named in the subject or beside a loss or a date. The
/// foot of a mail offers all of them.
fn products(evidence: &Evidence, facts: &Facts) -> Vec<String> {
    let content = &evidence.content;
    let mut said = vec![content.subject.as_str()];
    for found in facts.text.findings.iter().filter(|found| found.counts) {
        if matches!(found.what, What::Loss(_) | What::Deadline(_))
            && let Some(text) = content.text_of(found.source.part)
            && let Some(place) = phrase::around(text, found.source.start..found.source.end)
        {
            said.extend(text.get(place));
        }
    }
    let is_said = |words: &Regex| said.iter().any(|said| words.is_match(said));
    let named = PRODUCTS.iter().filter(|(_, words)| is_said(words));
    named.map(|(name, _)| (*name).to_owned()).collect()
}
