//! What a mail is about. It chooses icon and group, and tells which
//! organisations send infrastructure mail.

use std::{collections::HashSet, sync::LazyLock};

use letter_core::{MessageContent, SectionKind};
use regex::Regex;
use serde::Deserialize;

use crate::{
    domain::mask::within,
    model::{
        facts::{MailKind, SenderFacts, TextFacts},
        finding::What,
        parties::Party,
        sender::Relation,
    },
};

/// The subject and this much of the text show the topic.
const MAX_BYTES: usize = 8 * 1024;
/// A code stands near the word that announces it.
const CODE_DISTANCE: usize = 80;

#[derive(Deserialize)]
struct Lists {
    infrastructure: Words,
    money: Words,
    travel: Words,
    security: Words,
    social: Words,
    advert: Words,
    code: Words,
}

#[derive(Deserialize)]
struct Words {
    #[serde(deserialize_with = "pattern")]
    strong: Regex,
    #[serde(default, deserialize_with = "some_pattern")]
    weak: Option<Regex>,
}

fn pattern<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Regex, D::Error> {
    let words = Vec::<String>::deserialize(source)?;
    Regex::new(&format!(r"(?i)(?:^|\b)(?:{})", words.join("|"))).map_err(serde::de::Error::custom)
}

fn some_pattern<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Option<Regex>, D::Error> {
    pattern(source).map(Some)
}

static LISTS: LazyLock<Lists> = LazyLock::new(|| {
    toml::from_str(include_str!("kinds.toml")).expect("the word lists are part of the program")
});

static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:no-?reply|do-?not-?reply|abuse|support|alert|monitor|noc|admin|root|postmaster|mailer|daemon|notif|system|robot|cron|service|info|billing|security|helpdesk|ticket|status)")
        .expect("constant pattern")
});

static IP_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").expect("constant pattern"));

static CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:\d{4,8}|\d{3}[ -]\d{3})\b").expect("constant pattern"));

pub(crate) fn kind_of(
    content: &MessageContent,
    sender: &SenderFacts,
    words: &TextFacts,
) -> MailKind {
    let text = topic(content);
    let is_machine = is_machine(content, sender, words);
    let is_bulk = content.is_bulk();
    let names_things = IP_ADDRESS.is_match(&text)
        || words
            .findings
            .iter()
            .any(|finding| matches!(finding.what, What::Names(_)));
    // A person who writes about servers does not make a provider of an
    // employer, and neither does a newsletter about them.
    let may_be_infrastructure = names_things
        || (is_machine && !is_bulk)
        || words
            .findings
            .iter()
            .any(|finding| finding.what == What::ExistingService);
    let lists = &*LISTS;
    if may_be_infrastructure
        && (is_machine || !is_person(sender))
        && speaks_of(&lists.infrastructure, &text)
    {
        return MailKind::Infrastructure;
    }
    if speaks_of(&lists.security, &text) && is_machine {
        return MailKind::Security;
    }
    if speaks_of(&lists.social, &text) && is_machine {
        return MailKind::Social;
    }
    if is_bulk {
        return if speaks_of(&lists.advert, &text) {
            MailKind::Advert
        } else {
            MailKind::Newsletter
        };
    }
    if !is_machine {
        return MailKind::Person;
    }
    if speaks_of(&lists.money, &text) {
        MailKind::Money
    } else if speaks_of(&lists.travel, &text) {
        MailKind::Travel
    } else {
        MailKind::Unknown
    }
}

/// Whether the mail brings a one-time code, which is worth nothing in the next
/// digest.
pub(crate) fn has_one_time_code(content: &MessageContent) -> bool {
    if content.is_bulk() {
        return false;
    }
    let text = topic(content);
    LISTS.code.strong.find_iter(&text).any(|word| {
        let mut start = word.start().saturating_sub(CODE_DISTANCE);
        while !text.is_char_boundary(start) {
            start -= 1;
        }
        let near = within(&text[start..], word.end() - start + CODE_DISTANCE);
        CODE.is_match(near)
    })
}

fn is_person(sender: &SenderFacts) -> bool {
    matches!(sender.relation, Relation::KnownPerson { .. })
        || matches!(sender.party, Party::Person(_))
}

fn is_machine(content: &MessageContent, sender: &SenderFacts, words: &TextFacts) -> bool {
    content.is_bulk()
        || words.automatic.is_some()
        || content
            .auto_submitted
            .as_deref()
            .is_some_and(|mark| mark != "no")
        || ROLE.is_match(&sender.address)
}

fn speaks_of(words: &Words, text: &str) -> bool {
    if words.strong.is_match(text) {
        return true;
    }
    words.weak.as_ref().is_some_and(|weak| {
        let mut different = HashSet::new();
        weak.find_iter(text)
            .any(|word| different.insert(word.as_str().to_lowercase()) && different.len() > 1)
    })
}

/// The subject and the beginning of what was written now.
fn topic(content: &MessageContent) -> String {
    let mut topic = content.subject.clone();
    if let Some(part) = content.alternatives.first() {
        for (_, piece) in part.pieces(SectionKind::Newest) {
            topic.push('\n');
            topic.push_str(within(piece, MAX_BYTES));
            if topic.len() > MAX_BYTES {
                break;
            }
        }
    }
    topic
}
