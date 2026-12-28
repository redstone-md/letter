//! Hashes as a short text. In decimals they would be most of an analysis, and
//! there is one for each message.

use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use serde::{Deserialize, Deserializer, Serializer, de::Error};

/// How it stands in a file; older ones have a list of numbers.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Packed(String),
    Numbers(Vec<u64>),
}

pub fn serialize<S: Serializer>(hashes: &[u64], serializer: S) -> Result<S::Ok, S::Error> {
    let bytes: Vec<u8> = hashes.iter().flat_map(|hash| hash.to_le_bytes()).collect();
    serializer.serialize_str(&STANDARD_NO_PAD.encode(bytes))
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u64>, D::Error> {
    let text = match Stored::deserialize(deserializer)? {
        Stored::Numbers(hashes) => return Ok(hashes),
        Stored::Packed(text) => text,
    };
    let bytes = STANDARD_NO_PAD.decode(text).map_err(D::Error::custom)?;
    let (hashes, rest) = bytes.as_chunks();
    if rest.is_empty() {
        Ok(hashes
            .iter()
            .map(|hash| u64::from_le_bytes(*hash))
            .collect())
    } else {
        Err(D::Error::custom("a hash is cut off"))
    }
}
