use std::ops::Not;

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
    /// key.
    pub sender_name: String,
    /// Hashes of the masked sentences, in order, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "packed")]
    pub sentences: Vec<u64>,
    /// Those that the text has more than once, with their number, in order.
    /// They are not part of the key.
    pub repeated: Vec<(u64, u32)>,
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
    /// The key this text would have with any other name in the place of the one
    /// that subject and text share. Only of confirmed mail, so that nobody
    /// else can teach what a name is.
    #[serde(default)]
    pub frame: Option<TextKey>,
    /// Only a complete text may ever match a decision.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub is_complete: bool,
}
