//! Addresses and hosts in a text.

use std::{collections::BTreeSet, net::IpAddr, sync::LazyLock};

use super::Things;
use crate::{
    domain::expression::Expression,
    model::{incident::Topic, parties::ObjectKind},
};

/// `mail.host.example`, but not "v1.2".
static DOTTED: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^(?:[a-z0-9_-]+\.)+[a-z][a-z0-9-]*[a-z0-9]$").expect("constant pattern")
});
/// `web-1`, `db02`, `node-3-eu`.
static NUMBERED: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^[a-z]{2,}(?:-[a-z]+)*-?\d{1,4}(?:-[a-z0-9]+)*$").expect("constant pattern")
});
/// They look like a host and are none.
static TERM: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^(?:ipv[46]|http[23]|utf-?8|md5|sha\d+|pop3|as\d+)$")
        .expect("constant pattern")
});
/// Signs that stand around a word.
const EDGES: &str = "[](){}<>\"'`«»„“”‚‘’:;,.!?*|=~–—-_";
/// "from 203.0.113.7", "from the address 203.0.113.7"
const SOURCE_REACH: usize = 3;
/// One host is hardly written in more ways.
const MOST_FORMS: usize = 8;

pub fn trimmed(piece: &str) -> &str {
    piece.trim_matches(|sign| EDGES.contains(sign))
}

/// An address, with its network but without a port.
pub fn address(word: &str) -> Option<String> {
    let plain = word.replace("[.]", ".").replace("[:]", ":");
    if let Ok(address) = plain.parse::<IpAddr>() {
        return Some(address.to_string());
    }
    if let Some((host, rest)) = plain.split_once('/')
        && let Ok(address) = host.parse::<IpAddr>()
    {
        let whole = if address.is_ipv4() { 32 } else { 128 };
        let is_network = rest.parse::<u8>().is_ok_and(|bits| bits < whole);
        return Some(if is_network {
            format!("{address}/{rest}")
        } else {
            address.to_string()
        });
    }
    let (host, port) = plain.rsplit_once(':')?;
    let address = host.trim_matches(['[', ']']).parse::<IpAddr>().ok()?;
    port.parse::<u16>().is_ok().then(|| address.to_string())
}

pub struct Names<'a> {
    things: &'a Things<'a>,
    /// Attacks tell where they come from.
    has_sources: bool,
    addresses: BTreeSet<String>,
    hosts: BTreeSet<String>,
    /// They only look like the names of hosts.
    likely: BTreeSet<String>,
}

impl<'a> Names<'a> {
    pub fn new(things: &'a Things<'a>, topic: Topic) -> Self {
        Self {
            things,
            has_sources: topic == Topic::Attack,
            addresses: BTreeSet::new(),
            hosts: BTreeSet::new(),
            likely: BTreeSet::new(),
        }
    }

    pub fn read(&mut self, text: &str) {
        let is_gap = |sign: char| sign.is_whitespace() || "<>\"«»“”(),;|".contains(sign);
        // Without the addresses: "Sources: 203.0.113.7, 203.0.113.8"
        let mut before: Vec<&str> = Vec::new();
        for piece in text.split(is_gap) {
            let word = trimmed(piece);
            if word.is_empty() {
                continue;
            }
            if let Some(address) = address(word) {
                if !(self.has_sources && self.is_source(&before)) {
                    self.addresses.insert(address);
                }
                continue;
            }
            if !word.contains("://") && !word.contains('@') {
                self.host(&word.to_lowercase());
            }
            before.push(word);
        }
    }

    /// "web-1/http" is one name.
    fn host(&mut self, word: &str) {
        let (host, part) = word.split_once('/').unwrap_or((word, ""));
        let host = trimmed(host).split(':').next().unwrap_or_default();
        if host.is_empty() {
            return;
        }
        let name = if part.starts_with(char::is_alphabetic) {
            format!("{host}/{part}")
        } else {
            host.to_owned()
        };
        let is_mine = self.things.objects.iter().any(|object| {
            object.kind != ObjectKind::Address && object.value.eq_ignore_ascii_case(host)
        });
        let is_sender = self.things.sender.is_some_and(|sender| {
            host == sender || host.strip_prefix("www.").is_some_and(|host| host == sender)
        });
        if is_mine || (DOTTED.is_match(host) && !is_sender) {
            self.hosts.insert(name);
        } else if NUMBERED.is_match(host) && !TERM.is_match(host) {
            self.likely.insert(name);
        }
    }

    fn is_source(&self, before: &[&str]) -> bool {
        let words = self.things.words;
        before
            .iter()
            .rev()
            .take(SOURCE_REACH)
            .find_map(|word| {
                let is_target = words.is(&words.target, word);
                (is_target || words.is(&words.source, word)).then_some(!is_target)
            })
            .unwrap_or(false)
    }

    pub fn is_empty(&self) -> bool {
        self.addresses.is_empty() && self.hosts.is_empty() && self.likely.is_empty()
    }

    pub fn has(&self, name: &str) -> bool {
        let of_host = |known: &String| {
            known == name || known.split('/').next().is_some_and(|host| host == name)
        };
        self.addresses.contains(name) || self.hosts.iter().any(of_host)
    }

    /// Whether all of them stand in a text already.
    pub fn are_in(&self, text: &str) -> bool {
        let mut names = self.addresses.iter().chain(self.hosts());
        names.all(|name| text.contains(name.as_str()))
    }

    fn hosts(&self) -> &BTreeSet<String> {
        if self.hosts.is_empty() {
            &self.likely
        } else {
            &self.hosts
        }
    }

    /// One host, one address, or one host with its address.
    pub fn one(&self) -> Option<String> {
        let mut hosts: Vec<&String> = self.hosts().iter().collect();
        if hosts.len() > MOST_FORMS {
            return None;
        }
        // "web-1.example.org (web-1)"
        let all = hosts.clone();
        hosts.retain(|host| {
            !all.iter().any(|other| {
                other
                    .strip_prefix(host.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
            })
        });
        let addresses: Vec<&String> = self.addresses.iter().collect();
        match (hosts.as_slice(), addresses.as_slice()) {
            ([host], []) => Some((*host).clone()),
            ([], [address]) => Some((*address).clone()),
            ([host], [address]) => Some(format!("{host} ({address})")),
            _ => None,
        }
    }
}
