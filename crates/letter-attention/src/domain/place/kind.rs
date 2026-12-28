//! What a mail is about. It chooses icon and group, and tells which
//! organisations send infrastructure mail.

use std::{collections::HashSet, sync::LazyLock};

use letter_core::{Alternative, ContentMark, MessageContent, SectionKind};
use regex::Regex;
use serde::Deserialize;

use crate::{
    domain::{amount::names_amount, mask::within, role::is_role},
    model::{
        evidence::Evidence,
        facts::{MailKind, SenderFacts, TextFacts},
        finding::What,
        parties::Party,
        sender::Relation,
    },
};

/// The subject and this much of the text show the topic.
const MAX_BYTES: usize = 8 * 1024;

#[derive(Deserialize)]
struct Lists {
    infrastructure: Words,
    money: Words,
    travel: Words,
    security: Words,
    social: Words,
    advert: Words,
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

static IP_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").expect("constant pattern"));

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
    let is_security = is_machine && speaks_of(&lists.security, &text);
    // "New sign-in from 192.0.2.77" is about the reader, not about a server,
    // unless one of the reader's own is named or about to be lost.
    let is_about_service = words
        .findings
        .iter()
        .any(|finding| matches!(finding.what, What::Names(_) | What::ExistingService));
    if is_security && !is_about_service {
        return MailKind::Security;
    }
    if may_be_infrastructure
        && (is_machine || !is_person(sender))
        && speaks_of(&lists.infrastructure, &text)
    {
        return MailKind::Infrastructure;
    }
    if is_security {
        return MailKind::Security;
    }
    if speaks_of(&lists.social, &text) && is_machine {
        return MailKind::Social;
    }
    if is_bulk {
        // Every newsletter has words about payment somewhere below. A bill
        // says it in the subject.
        let is_about = |words| speaks_of(words, &content.subject);
        return if speaks_of(&lists.advert, &text) {
            MailKind::Advert
        } else if is_about(&lists.money) {
            MailKind::Money
        } else if is_about(&lists.travel) {
            MailKind::Travel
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
    super::code::stands_in(&topic(content))
}

/// What people search for, and what a program that reads mail gets only when the
/// user allows it. No place depends on it, so unlike the place it is found in
/// every part of the mail, in bulk mail and in what was quoted or passed on.
pub(crate) fn marks(evidence: &Evidence, sender: &SenderFacts) -> Vec<ContentMark> {
    let content = &evidence.content;
    let texts = content.alternatives.iter().map(|part| part.text.as_str());
    let has_code = std::iter::once(content.subject.as_str())
        .chain(texts)
        .any(super::code::stands_in);
    // Two people may well write about a new login.
    let is_between_people = evidence.is_outgoing || is_person(sender);
    let speaks_of_sign_in = |part: &Alternative, kind| {
        part.pieces(kind)
            .any(|(_, piece)| speaks_of(&LISTS.security, within(piece, MAX_BYTES)))
    };
    let is_sign_in = (!is_between_people && speaks_of(&LISTS.security, &content.subject))
        || content.alternatives.iter().any(|part| {
            speaks_of_sign_in(part, SectionKind::Forwarded)
                || (!is_between_people && speaks_of_sign_in(part, SectionKind::Newest))
        });
    [
        (has_code, ContentMark::Code),
        (is_sign_in, ContentMark::SignIn),
        (names_amount(content), ContentMark::Amount),
    ]
    .into_iter()
    .filter_map(|(is_there, mark)| is_there.then_some(mark))
    .collect()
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
        || is_role(&sender.address)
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
