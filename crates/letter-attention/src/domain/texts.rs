//! Text keys, and whether two texts are the same.

use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

use letter_core::{Alternative, Attachment, Gap, MessageContent};
use regex::Regex;
use sha2::{Digest, Sha256};

use super::mask::{Masker, link_domain, within};
use crate::model::{
    parties::Party,
    text::{TextKey, TextPrint},
};

/// Pictures and links beyond this are not compared.
const MAX_PARTS: usize = 500;
/// Share of the sentences that makes a text "like this one" for raising.
const ALIKE_PERCENT: usize = 60;
const KEY_BYTES: usize = 16;

/// Ids in the address of a picture: with a digit, or too long for a word.
static PICTURE_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\w-]*\d[\w-]*|[\w-]{20,}").expect("constant pattern"));

/// One print for each displayed alternative.
pub(crate) fn prints(content: &MessageContent, party: &Party, masker: &Masker) -> Vec<TextPrint> {
    let subject = masker.line(&content.subject);
    let mut file_types: Vec<String> = content
        .attachments
        .iter()
        .filter(|file| !file.is_signature())
        .map(file_type)
        .collect();
    file_types.sort();
    file_types.dedup();
    let mut picture_sizes: Vec<u64> = pictures_of(content).map(|picture| picture.size).collect();
    picture_sizes.sort_unstable();
    picture_sizes.dedup();
    let was_read = !content.gaps.iter().any(hides_text);
    content
        .alternatives
        .iter()
        .map(|part| {
            let mut print = print_of(part, party, masker);
            print.subject_mask.clone_from(&subject);
            print.file_types.clone_from(&file_types);
            print.picture_sizes.clone_from(&picture_sizes);
            print.is_complete &= was_read;
            print.key = key_of(&print);
            print
        })
        .collect()
}

fn print_of(part: &Alternative, party: &Party, masker: &Masker) -> TextPrint {
    let sentences = masker.sentences(&part.text);
    let mut pictures = BTreeMap::new();
    for picture in part.pictures.iter().take(MAX_PARTS) {
        *pictures.entry(picture_mask(picture)).or_insert(0) += 1;
    }
    let mut link_domains: Vec<String> = part
        .links
        .iter()
        .take(MAX_PARTS)
        .map(|link| link_domain(&link.target))
        .collect();
    link_domains.sort();
    link_domains.dedup();
    TextPrint {
        part: part.kind,
        key: TextKey(String::new()),
        party: party.clone(),
        subject_mask: String::new(),
        sentences: sentences
            .masks
            .iter()
            .map(|mask| short_hash(mask))
            .collect(),
        pictures: pictures.into_iter().collect(),
        link_domains,
        file_types: Vec::new(),
        picture_sizes: Vec::new(),
        is_complete: part.is_complete
            && sentences.is_complete
            && part.pictures.len() <= MAX_PARTS
            && part.links.len() <= MAX_PARTS,
    }
}

/// Everything that is compared goes into the key, also pictures, link domains
/// and files. So an equal key is the whole match of specification 5.5, and a
/// decision needs no second look at a stored example.
fn key_of(print: &TextPrint) -> TextKey {
    let party = match &print.party {
        Party::Organisation(id) => format!("o:{}", id.as_str()),
        Party::Person(address) => format!("p:{address}"),
    };
    let mut digest = Fields::new();
    digest.add("text 1");
    digest.add(match print.part {
        letter_core::AlternativeKind::Plain => "plain",
        letter_core::AlternativeKind::Html => "html",
    });
    digest.add(&party);
    digest.add(&print.subject_mask);
    digest.list(print.sentences.iter().map(u64::to_string));
    digest.list(print.pictures.iter().map(|(mask, n)| format!("{n} {mask}")));
    digest.list(print.link_domains.iter().cloned());
    digest.list(print.file_types.iter().cloned());
    TextKey(digest.finish())
}

/// Whether a text is close enough to a decided one to be brought forward, or
/// to be called a changed version of it. Never enough to lower a mail.
pub(crate) fn resembles(text: &TextPrint, decided: &TextPrint) -> bool {
    let has_words = decided.subject_mask.chars().any(char::is_alphabetic);
    if has_words && text.subject_mask == decided.subject_mask {
        return true;
    }
    let present: HashSet<_> = text.sentences.iter().collect();
    let shared = decided
        .sentences
        .iter()
        .filter(|sentence| present.contains(sentence))
        .count();
    shared > 0 && shared * 100 >= decided.sentences.len() * ALIKE_PERCENT
}

/// Attached pictures and those that stand in the page.
pub(crate) fn pictures_of(content: &MessageContent) -> impl Iterator<Item = &Attachment> {
    let attached = content.attachments.iter();
    attached
        .filter(|file| file.media_type.starts_with("image/"))
        .chain(&content.embedded)
        .take(MAX_PARTS)
}

/// Whether a part is missing whose words the rules would have needed.
pub(crate) fn hides_text(gap: &Gap) -> bool {
    !matches!(gap, Gap::File(_) | Gap::BrokenCalendar)
}

/// The unmasked wording, so that two mails that differ only in a number are
/// two mails.
pub(crate) fn wording(content: &MessageContent) -> String {
    let mut digest = Fields::new();
    digest.add(&content.subject);
    digest.list(content.alternatives.iter().map(|part| part.text.as_str()));
    digest.finish()
}

/// A digest over fields that cannot run into each other.
pub(crate) struct Fields(Sha256);

impl Fields {
    pub fn new() -> Self {
        Self(Sha256::new())
    }

    pub fn add(&mut self, field: &str) {
        self.0.update((field.len() as u64).to_le_bytes());
        self.0.update(field.as_bytes());
    }

    pub fn list<T: AsRef<str>>(&mut self, fields: impl IntoIterator<Item = T>) {
        let mut count = 0_u64;
        for field in fields {
            self.add(field.as_ref());
            count += 1;
        }
        self.add(&format!("{count} in the list"));
    }

    pub fn finish(self) -> String {
        let hash = self.0.finalize();
        hash.iter()
            .take(KEY_BYTES)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

fn short_hash(sentence: &str) -> u64 {
    let hash = Sha256::digest(sentence.as_bytes());
    hash.iter()
        .take(8)
        .fold(0, |sum, byte| (sum << 8) | u64::from(*byte))
}

fn picture_mask(address: &str) -> String {
    let address = address.trim();
    if address.starts_with("cid:") || address.starts_with("data:") {
        // Embedded pictures get a new name in every mail; their number stays.
        return address.split(':').next().unwrap_or_default().to_owned();
    }
    let path = address
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .map_or("", |(_, path)| path);
    let path = PICTURE_ID.replace_all(within(path, 500), "#");
    format!("{}/{path}", link_domain(address))
}

fn file_type(file: &Attachment) -> String {
    if !file.media_type.is_empty() && file.media_type != "application/octet-stream" {
        return file.media_type.clone();
    }
    let ending = file.name.rsplit_once('.').map_or("", |(_, ending)| ending);
    format!("file {}", within(ending, 10).to_lowercase())
}
