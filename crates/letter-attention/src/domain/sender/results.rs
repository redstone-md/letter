//! Reads `Authentication-Results` (RFC 8601) and `Received-SPF` (RFC 7208).

use super::header_line::HeaderLine;
use crate::domain::organisation::domain_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    Dkim,
    Spf,
    Dmarc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Pass,
    Fail,
    /// Checked, with nothing to say: `none`, `neutral`, `permerror`.
    Nothing,
    /// The check could not be made now. Says nothing about the sender.
    Undecided,
}

impl Outcome {
    fn parse(word: &str) -> Self {
        match word {
            "pass" => Self::Pass,
            "fail" | "hardfail" | "softfail" => Self::Fail,
            "none" | "neutral" | "policy" | "permerror" | "bestguesspass" => Self::Nothing,
            _ => Self::Undecided,
        }
    }
}

/// One finding of a receiving server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Check {
    pub method: Method,
    pub outcome: Outcome,
    /// The domain it is about: who signed, the envelope sender, or the visible
    /// From. `None` when the server does not say.
    pub domain: Option<String>,
}

/// The name of the server that signed the line, and its findings. `None` when
/// there is no name, so that nobody vouches for them.
pub(super) fn read_results(line: &HeaderLine) -> Option<(String, Vec<Check>)> {
    let (head, results) = line.parts.split_first()?;
    let server = head.split_whitespace().next()?.to_lowercase();
    if server.contains('=') {
        return None;
    }
    let checks = results.iter().filter_map(|part| check_of(part)).collect();
    Some((server, checks))
}

fn check_of(part: &str) -> Option<Check> {
    let mut words = part.split_whitespace();
    let (method, outcome) = words.next()?.split_once('=')?;
    let (method, properties): (_, &[&str]) = match method.split('/').next()?.to_lowercase().as_str()
    {
        "dkim" => (Method::Dkim, &["header.d", "header.i"]),
        "spf" => (Method::Spf, &["smtp.mailfrom", "smtp.mail"]),
        "dmarc" => (Method::Dmarc, &["header.from"]),
        _ => return None,
    };
    let domain = properties
        .iter()
        .find_map(|name| value_of(words.clone(), name));
    // A result about the greeting says nothing about the envelope sender, which
    // some servers report right after it.
    if method == Method::Spf && domain.is_none() && value_of(words, "smtp.helo").is_some() {
        return None;
    }
    Some(Check {
        method,
        outcome: Outcome::parse(&outcome.to_lowercase()),
        domain: domain.and_then(domain_in),
    })
}

/// The server that wrote a `Received-SPF` line, if the line says so, and what
/// it found about the envelope sender.
pub(super) fn read_spf(line: &HeaderLine) -> Option<(Option<String>, Check)> {
    let mut words = line.parts.iter().flat_map(|part| part.split_whitespace());
    let outcome = Outcome::parse(&words.next()?.to_lowercase());
    let value = |key| value_of(words.clone(), key);
    if value("identity").is_some_and(|identity| !identity.eq_ignore_ascii_case("mailfrom")) {
        return None;
    }
    // "spf.icloud.com: domain of bounce@host.example designates 192.0.2.7 ..."
    let comment = line.comments.first();
    let server = value("receiver")
        .or_else(|| Some(comment?.split_once(':')?.0))
        .map(|name| name.trim().to_lowercase());
    let sender = value("envelope-from").or_else(|| {
        let (_, after) = comment?.split_once("domain of ")?;
        after.split_whitespace().next()
    });
    let check = Check {
        method: Method::Spf,
        outcome,
        domain: sender.and_then(domain_in),
    };
    Some((server, check))
}

fn value_of<'a>(mut words: impl Iterator<Item = &'a str>, key: &str) -> Option<&'a str> {
    words.find_map(|word| {
        let (name, value) = word.split_once('=')?;
        name.eq_ignore_ascii_case(key).then_some(value)
    })
}

/// The domain of `@host.example`, `<bounce@host.example>` or `host.example`.
fn domain_in(value: &str) -> Option<String> {
    let value = value.trim_matches(['<', '>', '"']);
    match value.contains('@') {
        true => domain_of(value),
        false => domain_of(&format!("@{value}")),
    }
}
