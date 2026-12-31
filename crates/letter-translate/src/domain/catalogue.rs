use std::{collections::BTreeSet, fmt};

use serde::Deserialize;

/// The language in the middle: each model leads to or from it.
const HUB: &str = "en";

/// From one language to another, as the codes of `letter_attention::Language`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LanguagePair {
    pub from: String,
    pub to: String,
}

impl LanguagePair {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

impl fmt::Display for LanguagePair {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{}", self.from, self.to)
    }
}

/// One file of a model, as it lies on the server and as it is used.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ModelFile {
    /// Below the address of the catalogue.
    pub path: String,
    /// Bytes of the download.
    pub packed: u64,
    pub packed_sha256: String,
    /// Bytes after unpacking.
    pub size: u64,
    pub sha256: String,
}

/// What translates in one direction.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Model {
    pub from: String,
    pub to: String,
    pub version: String,
    pub model: ModelFile,
    pub vocab: ModelFile,
}

impl Model {
    pub fn pair(&self) -> LanguagePair {
        LanguagePair::new(&self.from, &self.to)
    }

    /// Bytes to download.
    pub fn download(&self) -> u64 {
        self.model.packed + self.vocab.packed
    }

    /// Bytes on the disk.
    pub fn size(&self) -> u64 {
        self.model.size + self.vocab.size
    }
}

/// The models that lead from one language to another, one after the other.
pub type Route<'a> = Vec<&'a Model>;

/// All models that this version of Letter knows, with their sums.
#[derive(Debug, Clone, Deserialize)]
pub struct Catalogue {
    /// The address before each path.
    pub origin: String,
    #[serde(rename = "pair")]
    pub models: Vec<Model>,
}

impl Catalogue {
    /// The list that is built into the program.
    pub fn built_in() -> Self {
        toml::from_str(include_str!("../../data/models.toml")).expect("the list was tested")
    }

    fn model(&self, from: &str, to: &str) -> Option<&Model> {
        let mut models = self.models.iter();
        models.find(|model| model.from == from && model.to == to)
    }

    pub fn route(&self, pair: &LanguagePair) -> Option<Route<'_>> {
        if pair.from == pair.to {
            return None;
        }
        if let Some(direct) = self.model(&pair.from, &pair.to) {
            return Some(vec![direct]);
        }
        let first = self.model(&pair.from, HUB)?;
        Some(vec![first, self.model(HUB, &pair.to)?])
    }

    /// The languages that a mail can be translated into or from.
    pub fn languages(&self) -> BTreeSet<&str> {
        self.models
            .iter()
            .flat_map(|model| [model.from.as_str(), model.to.as_str()])
            .collect()
    }
}
