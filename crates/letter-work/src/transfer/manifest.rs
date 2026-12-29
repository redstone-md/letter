//! The first entry of an export: what the others are, and who can read them.

use chrono::{DateTime, Utc};
use sanitize_filename::{OptionsForCheck, is_sanitized_with_options};
use serde::{Deserialize, Serialize};

use super::error::TransferError;

const KIND: &str = "letter-export";
/// Grows when an older program could not read the file, or would lose something.
const FORMAT: u32 = 1;
pub(super) const MOST_THEMES: usize = 200;
const LONGEST_NAME: usize = 64;
const LONGEST_VERSION: usize = 32;
const KILOBYTE: u64 = 1024;
const MEGABYTE: u64 = 1024 * KILOBYTE;

/// One entry beside the manifest. There are no others, so a name in a file never
/// becomes a path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PartName {
    Settings,
    Accounts,
    Replies,
    SpamModel,
    /// By its id, the name of its file without the ending.
    Theme(String),
    Work,
}

impl PartName {
    fn parse(entry: &str) -> Option<Self> {
        Some(match entry {
            "settings.toml" => Self::Settings,
            "accounts.toml" => Self::Accounts,
            "replies.toml" => Self::Replies,
            "spam.toml" => Self::SpamModel,
            "work.sqlite3" => Self::Work,
            _ => Self::theme(entry.strip_prefix("themes/")?.strip_suffix(".toml")?)?,
        })
    }

    /// `None` when some system could not store a file of this name, or would
    /// store it elsewhere.
    pub fn theme(id: &str) -> Option<Self> {
        let everywhere = OptionsForCheck {
            windows: true,
            truncate: true,
        };
        let is_usable = !id.is_empty()
            && id.chars().count() <= LONGEST_NAME
            && !id.starts_with('.')
            && is_sanitized_with_options(id, everywhere);
        is_usable.then(|| Self::Theme(id.to_owned()))
    }

    pub fn entry(&self) -> String {
        match self {
            Self::Settings => "settings.toml".into(),
            Self::Accounts => "accounts.toml".into(),
            Self::Replies => "replies.toml".into(),
            Self::SpamModel => "spam.toml".into(),
            Self::Theme(id) => format!("themes/{id}.toml"),
            Self::Work => "work.sqlite3".into(),
        }
    }

    /// Far above what a mailbox of many years holds.
    pub fn largest(&self) -> u64 {
        match self {
            Self::Settings | Self::Accounts | Self::Replies => 4 * MEGABYTE,
            Self::SpamModel => 64 * MEGABYTE,
            Self::Theme(_) => 256 * KILOBYTE,
            Self::Work => 16 * KILOBYTE * MEGABYTE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Part {
    pub name: String,
    pub size: u64,
}

/// What every program can read, whatever comes after it.
#[derive(Deserialize)]
struct Heading {
    kind: String,
    format: u32,
    written_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Manifest {
    kind: String,
    format: u32,
    pub written_by: String,
    pub made_at: DateTime<Utc>,
    /// The layout of `work.sqlite3`.
    pub layout: i64,
    pub parts: Vec<Part>,
}

impl Manifest {
    pub const ENTRY: &str = "manifest.json";
    pub const LARGEST: u64 = 256 * KILOBYTE;

    pub fn new(made_at: DateTime<Utc>, layout: i64, parts: Vec<Part>) -> Self {
        Self {
            kind: KIND.into(),
            format: FORMAT,
            written_by: env!("CARGO_PKG_VERSION").into(),
            made_at,
            layout,
            parts,
        }
    }

    pub fn parse(text: &[u8], newest_layout: i64) -> Result<Self, TransferError> {
        let heading: Heading =
            serde_json::from_slice(text).map_err(|_| TransferError::NotAnExport)?;
        if heading.kind != KIND {
            return Err(TransferError::NotAnExport);
        }
        let needed = version(&heading.written_by);
        if heading.format > FORMAT {
            return Err(TransferError::NewerProgram { needed });
        }
        let manifest: Self = serde_json::from_slice(text)
            .map_err(|error| TransferError::Damaged(error.to_string()))?;
        if manifest.layout > newest_layout {
            return Err(TransferError::NewerProgram { needed });
        }
        Ok(Self {
            written_by: needed,
            ..manifest
        })
    }

    /// The parts with their sizes, in the order in which they stand.
    pub fn named_parts(&self) -> Result<Vec<(PartName, u64)>, TransferError> {
        let mut parts: Vec<(PartName, u64)> = Vec::new();
        for part in &self.parts {
            let name = PartName::parse(&part.name)
                .filter(|name| !parts.iter().any(|(known, _)| known == name))
                .ok_or_else(|| TransferError::Damaged("a part with a wrong name".into()))?;
            if part.size > name.largest() || parts.len() > MOST_THEMES + 5 {
                return Err(TransferError::TooLarge);
            }
            parts.push((name, part.size));
        }
        Ok(parts)
    }

    /// Whether a newer program than this one wrote it. What cannot be read then
    /// is new rather than wrong.
    pub fn is_from_newer(&self) -> bool {
        let numbers = |version: &str| {
            let numbers = version
                .split(['.', '-'])
                .map_while(|part| part.parse::<u64>().ok());
            numbers.collect::<Vec<_>>()
        };
        numbers(&self.written_by) > numbers(env!("CARGO_PKG_VERSION"))
    }
}

/// It is shown to the user, so it says nothing but a version.
fn version(text: &str) -> String {
    let is_part = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+');
    text.chars().filter(is_part).take(LONGEST_VERSION).collect()
}
