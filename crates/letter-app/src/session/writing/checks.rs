//! What a letter is looked at for before it leaves (section 14.1). Nothing here
//! keeps it back but what a server would refuse anyway.

use std::{
    collections::BTreeSet,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::LazyLock,
};

use letter_mail::{Address, Original};
use regex::Regex;

use super::{Letter, LetterFile};

/// So many people who see each other's address are worth a word.
const MANY: usize = 10;
/// Text beyond this is not looked at.
const LOOKED_AT: usize = 100_000;

/// What is known around a letter. An empty one leaves out what needs it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// Everybody in the conversation, lowercase; empty for a new letter.
    pub thread: BTreeSet<String>,
    /// The own address they wrote to.
    pub written_to: Option<String>,
    /// Account numbers and domains that stand in the conversation.
    pub accounts: BTreeSet<String>,
    pub domains: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Concern {
    /// No server takes such an address.
    Broken(String),
    /// Parts of a forwarded mail that could not be read.
    NotRead(Vec<String>),
    /// The server did not say whether it took this letter before.
    MayHaveArrived,
    /// The word that speaks of a file.
    NoFile(String),
    NoSubject,
    LikeKnown {
        address: String,
        known: String,
    },
    /// They were not part of the conversation.
    Outside(String),
    OtherSender {
        address: String,
        usual: String,
    },
    OtherAccount(String),
    OtherDomain {
        domain: String,
        known: String,
    },
    ManySeen(usize),
}

impl Concern {
    /// Sending would fail or send something else than what is on screen.
    pub fn is_blocking(&self) -> bool {
        matches!(self, Self::Broken(_) | Self::NotRead(_))
    }
}

/// Everything worth a line, what keeps the letter back first. `sender` is the
/// address it leaves from, `known` everybody the user wrote to. A fault in here
/// must not stop a letter: then nothing is said.
pub fn concerns<'k>(
    letter: &Letter,
    sender: &str,
    around: &Surroundings,
    known: impl Iterator<Item = &'k str>,
) -> Vec<Concern> {
    let look = AssertUnwindSafe(|| look_at(letter, sender, around, known));
    catch_unwind(look).unwrap_or_else(|_| {
        tracing::error!("the checks before sending failed");
        Vec::new()
    })
}

fn look_at<'k>(
    letter: &Letter,
    sender: &str,
    around: &Surroundings,
    known: impl Iterator<Item = &'k str>,
) -> Vec<Concern> {
    let draft = &letter.draft;
    let recipients: Vec<_> = draft.recipients().collect();
    let broken = recipients
        .iter()
        .filter(|person| !is_address(&person.email));
    let mut found: Vec<_> = broken
        .map(|person| Concern::Broken(person.email.clone()))
        .collect();
    let missing = not_read(letter);
    if !missing.is_empty() {
        found.push(Concern::NotRead(missing));
    }
    let text = &draft.body[..draft.body.floor_char_boundary(LOOKED_AT)];
    let has_file = letter.files.iter().any(LetterFile::is_attached)
        || matches!(draft.original, Some(Original::Attached(_)));
    if !has_file && let Some(word) = speaks_of_file(text) {
        found.push(Concern::NoFile(word));
    }
    found.extend(near_misses(&recipients, around, known));
    if let Some(usual) = &around.written_to
        && !usual.eq_ignore_ascii_case(sender)
    {
        found.push(Concern::OtherSender {
            address: sender.to_owned(),
            usual: usual.clone(),
        });
    }
    if !around.accounts.is_empty() {
        let strange = accounts_in(text).into_iter();
        let mut strange = strange.filter(|number| !around.accounts.contains(number));
        found.extend(strange.next().map(Concern::OtherAccount));
    }
    found.extend(domains_in(text).into_iter().find_map(|domain| {
        let like = nearest(&domain, around.domains.iter().map(String::as_str))?;
        let known = like.to_owned();
        Some(Concern::OtherDomain { domain, known })
    }));
    let open = draft.to.len() + draft.cc.len();
    if open >= MANY {
        found.push(Concern::ManySeen(open));
    }
    if draft.subject.trim().is_empty() {
        found.push(Concern::NoSubject);
    }
    found
}

/// Whether mail can be addressed to it. Servers know better, but only after
/// "Send".
pub fn is_address(email: &str) -> bool {
    let Some((name, domain)) = email.rsplit_once('@') else {
        return false;
    };
    let is_plain = |sign: char| {
        !sign.is_whitespace() && !sign.is_control() && !"<>()[],;:\"\\@".contains(sign)
    };
    !name.is_empty()
        && email.len() <= 254
        && email.chars().filter(|sign| *sign != '@').all(is_plain)
        && !name.contains('@')
        && domain.contains('.')
        && domain.split('.').all(|part| !part.is_empty())
}

/// Files without content in a forwarded mail: the server could not be reached.
fn not_read(letter: &Letter) -> Vec<String> {
    let forwarded = match &letter.draft.original {
        Some(Original::Forwarded(_) | Original::Attached(_)) => &letter.files,
        _ => return Vec::new(),
    };
    let empty = forwarded.iter().filter_map(|file| match file {
        LetterFile::Kept(file) if file.data.is_empty() => Some(file.name.clone()),
        _ => None,
    });
    empty.collect()
}

fn near_misses<'k>(
    recipients: &[&Address],
    around: &Surroundings,
    known: impl Iterator<Item = &'k str>,
) -> Vec<Concern> {
    let strange: Vec<_> = recipients
        .iter()
        .map(|person| person.email.to_lowercase())
        .filter(|email| is_address(email) && !around.thread.contains(email))
        .collect();
    if strange.is_empty() {
        return Vec::new();
    }
    let known: BTreeSet<String> = known.map(str::to_lowercase).collect();
    let everybody = || known.iter().chain(&around.thread).map(String::as_str);
    let mut found = Vec::new();
    for address in strange {
        let like = (!known.contains(&address)).then(|| nearest(&address, everybody()));
        match like.flatten() {
            Some(like) => found.push(Concern::LikeKnown {
                known: like.to_owned(),
                address,
            }),
            None if !around.thread.is_empty() => found.push(Concern::Outside(address)),
            None => {}
        }
    }
    found
}

/// The known name that this one is mistyped or made up from.
fn nearest<'k>(name: &str, known: impl Iterator<Item = &'k str>) -> Option<&'k str> {
    /// Below this every short name is like every other.
    const SHORTEST: usize = 8;
    let mut nearest = None;
    for other in known {
        if other == name {
            return None;
        }
        let is_near = name.len() >= SHORTEST && name.len().abs_diff(other.len()) <= 2;
        if nearest.is_none() && is_near && strsim::osa_distance(name, other) <= 1 {
            nearest = Some(other);
        }
    }
    nearest
}

static FILE_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    let stems = "attached|attachments?|i attach|enclosed|вложен\\w*|вложил[аи]?|приложен[аоы]?|приложил[аи]?|прикрепл\\w+|\
        прикрепил[аи]?|прилага[юе]\\w*|приложени[ие] к письму|вкладенн[яі]|прикріпл\\w+|\
        přílo[hz]\\w*|přikládám\\w*|přilož\\w+|v příloze|anhang|beigefügt|angehängt|\
        ci-joint|pi[èe]ce jointe|adjunt[oa]s?|allegat[oi]|bijlage|załącz\\w+";
    Regex::new(&format!(r"(?i)\b(?:{stems})\b")).expect("the pattern is a constant")
});

/// Words that the user wrote, not those of a quotation.
fn speaks_of_file(text: &str) -> Option<String> {
    let mut own = text.lines().filter(|line| !line.starts_with('>'));
    own.find_map(|line| Some(FILE_WORDS.find(line)?.as_str().to_owned()))
}

static ACCOUNTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,3})?\b")
        .expect("the pattern is a constant")
});

/// Account numbers (IBAN) whose check digits are right, without spaces.
pub fn accounts_in(text: &str) -> BTreeSet<String> {
    let text = &text[..text.floor_char_boundary(LOOKED_AT)];
    let found = ACCOUNTS.find_iter(text).map(|found| {
        let signs = found.as_str().chars();
        signs
            .filter(|sign| !sign.is_whitespace())
            .collect::<String>()
    });
    found.filter(|number| is_iban(number)).collect()
}

/// The check of ISO 7064, MOD 97-10.
fn is_iban(number: &str) -> bool {
    let (Some(head), Some(rest)) = (number.get(..4), number.get(4..)) else {
        return false;
    };
    let digits = rest
        .chars()
        .chain(head.chars())
        .map(|sign| sign.to_digit(36));
    let remainder = digits.into_iter().try_fold(0, |sum, digit| {
        let digit = digit?;
        Some((sum * if digit > 9 { 100 } else { 10 } + digit) % 97)
    });
    number.len() >= 15 && remainder == Some(1)
}

static HOSTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bhttps?://(?:www\.)?([\p{L}\d.-]+\.\p{L}{2,})")
        .expect("the pattern is a constant")
});

/// Hosts of the links in a text, lowercase.
pub fn domains_in(text: &str) -> BTreeSet<String> {
    let text = &text[..text.floor_char_boundary(LOOKED_AT)];
    let hosts = HOSTS.captures_iter(text);
    hosts
        .filter_map(|host| Some(host.get(1)?.as_str().to_lowercase()))
        .collect()
}

/// The user asks something, and one person can answer.
pub fn asks_somebody(letter: &Letter) -> bool {
    let mut own = letter
        .draft
        .body
        .lines()
        .filter(|line| !line.starts_with('>'));
    // Signs behind the mark belong to an address, not to a question.
    let asks = |line: &str| {
        let mut words = line.split_whitespace();
        words.any(|word| {
            word.trim_end_matches(['!', ')', '"', '»', '”'])
                .ends_with('?')
        })
    };
    letter.draft.recipients().count() == 1 && own.any(asks)
}

#[cfg(test)]
#[path = "checks_tests.rs"]
mod tests;
