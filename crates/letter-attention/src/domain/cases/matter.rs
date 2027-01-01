//! What a reminder is about, in words that are the same at each of its stages:
//! "expires in 30 days", "expires tomorrow" and "has expired" of one domain.

use std::{collections::BTreeSet, sync::LazyLock};

use letter_core::{Alternative, MessageContent, SectionKind};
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
const NO_NAMES: [&str; 30] = [
    "and",
    "budget",
    "dashboard",
    "data",
    "database",
    "deadline",
    "files",
    "folder",
    "group",
    "id",
    "it",
    "lead",
    "leader",
    "manager",
    "member",
    "name",
    "number",
    "owner",
    "page",
    "plan",
    "report",
    "review",
    "site",
    "space",
    "status",
    "team",
    "that",
    "this",
    "which",
    "you",
];
/// "Invoice 2026-12" is one of that month, and "invoice 450 EUR" names a price.
static NO_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:19|20)\d\d(?:[-/]\d{1,2})?|\d{1,2}[-/](?:19|20)\d\d)$")
        .expect("constant pattern")
});
static CURRENCY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[.,]?\d*\s?(?:[€$£₽₴]|(?-i:[A-Z]{3})\b|(?i:euro?|kč|zł|грн|руб|dollar|pound))")
        .expect("constant pattern")
});
static INVOICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:invoice|bill|rechnung|facture|factura|fattura|fatura|faktur[aęy]|számla|счёт|счет",
        r"|рахунок)[\s:]*(?:number|nummer|num[ée]ro|n[úu]mero|no|nr|č|№|n[º°])?[\s.:#№]*",
        r"([\p{L}]{0,6}[-/]?\d[\p{L}\d/-]{2,30})",
    ))
    .expect("constant pattern")
});
/// A certificate for a domain ends on its own day, and so does the hosting.
static PRODUCTS: LazyLock<[(&str, Regex); 6]> = LazyLock::new(|| {
    [
        (
            "certificate",
            r"(?i)certifi|zertifi|certyfik|sertifi|сертифи|сертифік|\b(?:ssl|tls)\b",
        ),
        (
            "hosting",
            r"(?i)hosting|хостинг|web ?sp(?:ace|azio)|h[ée]bergement|alojamiento|hospedagem|tárhely",
        ),
        (
            "mailbox",
            r"(?i)mailbox|postfach|почтов|поштов|schránk|skrzynk|bo[îi]te|buzón|casella",
        ),
        ("server", r"(?i)\bserver|\bvps\b|сервер"),
        ("transfer", r"(?i)\btransfer|\bumzug|перенос"),
        ("backup", r"(?i)\bbackup|sicherung|sauvegarde|резервн|záloh"),
    ]
    .map(|(name, words)| (name, Regex::new(words).expect("constant pattern")))
});
/// "The mail plan for birch.example", "das Paket für birke.example": what is
/// said right before a domain names another thing than the domain.
static BEFORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"((?:\p{L}+[ \t]+){1,3})$").expect("constant pattern"));
/// Words there that name the domain itself or what becomes of it. Shorter ones
/// are articles and prepositions.
static SAYS_DOMAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:.{1,3}|dom[aäeéíiě].*|доме.*|tartom.*|alan|your|ihre?|eure?|deine?|votre|the|вашего|вашого",
        r"|names?|registr.*|реєстр.*|регистр.*|renew.*|expir.*|verl[aä]ng.*|erneu.*|термін|дії|срок|действия",
        r"|für|pour|para|with|that|this|from|over|dla|notice|reminder|warning)$",
    ))
    .expect("constant pattern")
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
    let text = format!("{}\n{}", content.subject, newest_text(content));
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

/// What the sender wrote himself, in the first version that says anything.
pub(super) fn newest_text(content: &MessageContent) -> String {
    let newest = |part: &Alternative| -> String {
        let pieces = part.pieces(SectionKind::Newest).map(|(_, text)| text);
        pieces.collect::<Vec<_>>().join("\n")
    };
    let mut texts = content.alternatives.iter().map(newest);
    texts
        .find(|text| !text.trim().is_empty())
        .unwrap_or_default()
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
        let number = found.get(1)?;
        let is_price = CURRENCY.is_match(&text[number.end()..]);
        let is_number = !is_price && !NO_NUMBER.is_match(number.as_str());
        is_number.then(|| format!("invoice {}", number.as_str().to_lowercase()))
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
    // "Suspended" and "closed for good" are two.
    let losses: BTreeSet<_> = losses().map(|loss| format!("{loss:?}")).collect();
    let losses: Vec<_> = losses.into_iter().collect();
    (!losses.is_empty()).then(|| format!("lock: {}: {}", losses.join(" "), title.join(" ")))
}

/// The words directly before a domain that no list knows.
fn other_things(before: &str) -> Vec<String> {
    let words = BEFORE.find(before).map(|found| found.as_str());
    let words = words.unwrap_or_default().split_whitespace();
    let is_known = |word: &str| PRODUCTS.iter().any(|(_, known)| known.is_match(word));
    words
        .filter(|word| !SAYS_DOMAIN.is_match(word) && !is_known(word))
        .map(str::to_owned)
        .collect()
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
    let named = named.map(|(name, _)| (*name).to_owned());
    let others = said.iter().flat_map(|said| {
        let said = said.to_lowercase();
        let before = host_names(&said).filter_map(|host| said.split(&host).next());
        before.flat_map(other_things).collect::<Vec<_>>()
    });
    let all: BTreeSet<_> = named.chain(others).collect();
    all.into_iter().collect()
}
