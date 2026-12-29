use std::{
    collections::{HashMap, HashSet},
    ops::Not,
};

use letter_core::AlternativeKind;
use serde::{Deserialize, Serialize};

use super::{packed, parties::Party};

/// The name of one wording of one sender: a digest of party and masked subject
/// and sentences. It is stored; the way it is computed belongs to the rule
/// version.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TextKey(pub String);

/// One displayed alternative with everything changeable masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPrint {
    pub part: AlternativeKind,
    pub key: TextKey,
    pub party: Party,
    pub subject_mask: String,
    /// The masked name beside the address of the sender. It is not part of the
    /// key. `None` in a print that was stored before Letter kept names: such a
    /// one proves nothing about the name of a later mail.
    #[serde(default)]
    pub sender_name: Option<String>,
    /// Hashes of the masked sentences, in order, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "packed")]
    pub sentences: Vec<u64>,
    /// Those that the text has more than once, with their number, in order.
    /// They are not part of the key.
    #[serde(default)]
    pub repeated: Vec<(u64, u32)>,
    /// The hash of a short sentence carries the ones before it. Here stands
    /// after it the hash of the sentence alone. They are not part of the match.
    #[serde(default)]
    pub alone: Vec<(u64, u64)>,
    /// Masked picture addresses with the number of times each is shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<(String, u32)>,
    /// Registrable domains of the links, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub link_domains: Vec<String>,
    /// Media types of the attachments, sorted, without signature files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_types: Vec<String>,
    /// Sizes of attached and embedded pictures, sorted, to know a logo again.
    /// They are not part of the key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picture_sizes: Vec<u64>,
    /// Subject and text in small pieces, to learn how the sender writes. Only
    /// of confirmed mail, so that nobody else can teach a habit. Empty when
    /// there are too many.
    #[serde(default)]
    pub units: Vec<Unit>,
    /// Places in `units` with a question, a demand, a date or a loss. One that
    /// was not found again counts as `u32::MAX`.
    #[serde(default)]
    pub asking: Vec<u32>,
    /// Digests of the mail addresses and bank accounts in it that belong to
    /// somebody else. Only of confirmed mail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<u32>,
    /// Only a complete text may ever match a decision.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub is_complete: bool,
}

impl TextPrint {
    /// The sentences as each stands alone, to find what two texts have in
    /// common. One other line in a table must not make the rest of it foreign.
    /// Too wide for the quiet gate.
    pub(crate) fn wording(&self) -> HashSet<u64> {
        let alone: HashMap<_, _> = self.alone.iter().copied().collect();
        let sentences = self.sentences.iter();
        sentences
            .map(|sentence| *alone.get(sentence).unwrap_or(sentence))
            .collect()
    }
}

/// A label, its value or a sentence: a short digest of the masked words, and
/// one bit for each word, to see what several units have in common. A label has
/// no bits. Two bare numbers keep the stored text small.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit(pub u32, pub u64);

impl Unit {
    pub fn is_label(self) -> bool {
        self.1 == 0
    }
}
