//! Reads what `build.rs` packed.

use std::{io::Read, sync::LazyLock};

use flate2::read::DeflateDecoder;

use super::Table;

const KEYS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/keys.pack"));
/// The tag, whether nearly every text is there, and the texts.
const PACKS: &[(&str, bool, &[u8])] = &include!(concat!(env!("OUT_DIR"), "/packs.rs"));
const END: char = '\0';
const MISSING: &str = "\u{1}";

/// Every key of any language, in the order of the packs.
static ALL_KEYS: LazyLock<String> = LazyLock::new(|| unpack(KEYS));

pub fn has(tag: &str) -> bool {
    PACKS.iter().any(|(language, ..)| *language == tag)
}

pub fn is_ready(tag: &str) -> bool {
    let mut packs = PACKS.iter();
    packs.any(|(language, is_ready, _)| *language == tag && *is_ready)
}

pub fn read(tag: &str) -> Option<Table> {
    let (.., pack) = PACKS.iter().find(|(language, ..)| *language == tag)?;
    let texts = unpack(pack);
    let pairs = ALL_KEYS.split(END).zip(texts.split(END));
    let known = pairs.filter(|(_, text)| *text != MISSING);
    Some(known.map(|(key, text)| (key, text.to_owned())).collect())
}

fn unpack(pack: &[u8]) -> String {
    let mut text = String::new();
    DeflateDecoder::new(pack)
        .read_to_string(&mut text)
        .expect("the build packed these texts");
    text
}
