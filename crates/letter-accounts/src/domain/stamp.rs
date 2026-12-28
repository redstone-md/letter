//! The short name and colour that tell the accounts apart in lists.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{account::Account, provider::domain_of};

const SHORTEST: usize = 2;
const LONGEST: usize = 6;
/// Names that say nothing about whose mailbox it is.
const GENERIC: &[&str] = &["info", "mail", "email", "office", "contact", "admin", "me"];

/// A stamp needs a short name of 2 to 6 letters or digits.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("\"{0}\" is not a short name of 2 to 6 letters or digits")]
pub struct InvalidShortName(String);

/// One of twelve colours that carry white letters. Written as `#1f5fae`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct StampColor(u32);

impl StampColor {
    pub const ALL: [Self; 12] = [
        Self(0x1f5fae),
        Self(0x4b5a78),
        Self(0xa23a2c),
        Self(0x6a45a8),
        Self(0x0f6f6c),
        Self(0x8a5a12),
        Self(0x9c2f67),
        Self(0x3d6b2c),
        Self(0xb0391e),
        Self(0x24408f),
        Self(0x5a4a3a),
        Self(0x5c6577),
    ];

    /// `0xRRGGBB`.
    pub fn rgb(self) -> u32 {
        self.0
    }
}

impl Default for StampColor {
    fn default() -> Self {
        Self::ALL[0]
    }
}

/// A colour edited into something else falls back, because the accounts must
/// load all the same.
impl From<String> for StampColor {
    fn from(text: String) -> Self {
        u32::from_str_radix(text.trim().trim_start_matches('#'), 16)
            .ok()
            .and_then(|rgb| Self::ALL.into_iter().find(|color| color.0 == rgb))
            .unwrap_or_default()
    }
}

impl From<StampColor> for String {
    fn from(color: StampColor) -> Self {
        format!("#{:06x}", color.0)
    }
}

/// Short name and colour of an account. The default is blank: it is filled
/// when the account is saved or loaded.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stamp {
    short_name: String,
    color: StampColor,
}

impl Stamp {
    pub fn new(short_name: &str, color: StampColor) -> Result<Self, InvalidShortName> {
        let short_name = short_name.trim();
        if !is_short_name(short_name) {
            return Err(InvalidShortName(short_name.to_owned()));
        }
        Ok(Self {
            short_name: short_name.to_owned(),
            color,
        })
    }

    pub fn short_name(&self) -> &str {
        &self.short_name
    }

    pub fn color(&self) -> StampColor {
        self.color
    }

    pub fn is_blank(&self) -> bool {
        self.short_name.is_empty()
    }

    /// Two accounts must not share a name, also not in another case.
    pub fn has_same_name(&self, other: &Self) -> bool {
        self.short_name.to_lowercase() == other.short_name.to_lowercase()
    }

    /// This stamp, if it can stand beside `others`; else one with a free name
    /// made from the address. A blank stamp also gets the least used colour.
    fn beside(self, address: &str, others: &[Self]) -> Self {
        let color = if self.is_blank() {
            least_used_color(others)
        } else {
            self.color
        };
        let is_free = !others.iter().any(|other| other.has_same_name(&self));
        if is_free && is_short_name(&self.short_name) {
            return self;
        }
        Self {
            short_name: free_name(address, others),
            color,
        }
    }
}

/// Gives a unique stamp to every account that has none, or shares its name.
pub fn complete_stamps(accounts: &mut [Account]) {
    for index in 0..accounts.len() {
        let others = accounts
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, account)| account.stamp.clone())
            .collect::<Vec<_>>();
        if let Some(account) = accounts.get_mut(index) {
            account.complete_stamp(&others);
        }
    }
}

impl Account {
    /// Keeps the stamp if it is unique beside `others`, else replaces its name.
    pub(crate) fn complete_stamp(&mut self, others: &[Stamp]) {
        self.stamp = std::mem::take(&mut self.stamp).beside(&self.address, others);
    }
}

fn is_short_name(name: &str) -> bool {
    (SHORTEST..=LONGEST).contains(&name.chars().count()) && name.chars().all(char::is_alphanumeric)
}

fn least_used_color(others: &[Stamp]) -> StampColor {
    let uses = |color: &StampColor| {
        others
            .iter()
            .filter(|other| !other.is_blank() && other.color == *color)
            .count()
    };
    StampColor::ALL
        .into_iter()
        .min_by_key(uses)
        .unwrap_or_default()
}

fn free_name(address: &str, others: &[Stamp]) -> String {
    let taken: HashSet<_> = others
        .iter()
        .map(|other| other.short_name.to_lowercase())
        .collect();
    let candidates = name_candidates(address);
    if let Some(free) = candidates.iter().find(|name| !taken.contains(*name)) {
        return free.clone();
    }
    let base = candidates.first().map_or("mail", String::as_str);
    (2_usize..)
        .map(|number| {
            let number = number.to_string();
            let room = LONGEST.saturating_sub(number.len());
            base.chars().take(room).chain(number.chars()).collect()
        })
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

/// The words before the `@`, then the domain: `ops.sol@mail.example` gives
/// `ops`, `sol`, `mail`.
fn name_candidates(address: &str) -> Vec<String> {
    let address = address.to_lowercase();
    let local = address.split('@').next().unwrap_or_default();
    let domain = domain_of(&address);
    let (generic, telling): (Vec<_>, Vec<_>) = local
        .split(|letter: char| !letter.is_alphanumeric())
        .partition(|word| GENERIC.contains(word));
    telling
        .into_iter()
        .chain(domain.split('.').next())
        .chain(generic)
        .map(|word| {
            word.chars()
                .filter(|letter| letter.is_alphanumeric())
                .take(LONGEST)
                .collect::<String>()
        })
        .filter(|word| is_short_name(word))
        .collect()
}
