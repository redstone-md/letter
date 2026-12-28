//! Text keys, and whether two texts are the same.

use std::collections::{BTreeMap, HashSet};

use letter_core::{Alternative, Attachment, Gap, MessageContent};
use sha2::{Digest, Sha256};

use super::{
    mask::{Masker, Sentence, Sentences, link_domain, loosened, within},
    names::shared_name,
    pictures,
};
use crate::model::{
    facts::SenderFacts,
    parties::Party,
    sender::Standing,
    text::{TextKey, TextPrint},
};

/// Pictures and links beyond this are not compared.
const MAX_PARTS: usize = 500;
/// Share of the sentences that makes a text "like this one" for raising.
const ALIKE_PERCENT: usize = 60;
const KEY_BYTES: usize = 16;

/// One print for each displayed alternative.
pub(crate) fn prints(
    content: &MessageContent,
    sender: &SenderFacts,
    masker: &Masker,
) -> Vec<TextPrint> {
    let is_proven = sender.standing == Standing::Proven;
    let subject = masker.line(&content.subject);
    let sender_name = masker.line(&content.sender().name);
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
    let pictures = content.attachments.len() + content.embedded.len();
    let was_read = !content.gaps.iter().any(hides_text) && pictures <= MAX_PARTS;
    content
        .alternatives
        .iter()
        .map(|part| {
            let sentences = masker.sentences(&part.text);
            let mut print = print_of(part, &sender.party, &sentences);
            print.subject_mask.clone_from(&subject);
            print.sender_name.clone_from(&sender_name);
            print.file_types.clone_from(&file_types);
            print.picture_sizes.clone_from(&picture_sizes);
            print.is_complete &= was_read;
            print.key = key_of(&print, &sentences);
            if is_proven {
                print.frame = frame_of(&print, &content.subject, &part.text, masker);
            }
            print
        })
        .collect()
}

/// The sentences of a part in the words of its sender, with the hash and in the
/// order that a print has them. `None` when they are divided in another way
/// now. The names that `masker` knows may be fewer than when the print was
/// made, so the hash need not come out of it again.
pub(crate) fn wordings(
    part: &Alternative,
    print: &TextPrint,
    masker: &Masker,
) -> Option<Vec<(u64, Sentence)>> {
    let sentences = masker.sentences(&part.text).list;
    let hashes = print.sentences.iter().copied();
    (sentences.len() == print.sentences.len()).then(|| hashes.zip(sentences).collect())
}

/// The key of the same text with a mask over the name it shares with the subject.
fn frame_of(print: &TextPrint, subject: &str, text: &str, masker: &Masker) -> Option<TextKey> {
    let name = shared_name(subject, text)?;
    let sentences = masker.sentences(&text.replace(name, "#"));
    let framed = TextPrint {
        subject_mask: masker.line(&subject.replace(name, "#")),
        ..print.clone()
    };
    Some(key_of(&framed, &sentences))
}

fn print_of(part: &Alternative, party: &Party, sentences: &Sentences) -> TextPrint {
    let mut shown = BTreeMap::new();
    for picture in part.pictures.iter().take(MAX_PARTS) {
        *shown.entry(pictures::mask(picture)).or_insert(0) += 1;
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
        sender_name: String::new(),
        repeated: sentences
            .list
            .iter()
            .filter(|sentence| sentence.count > 1)
            .map(|sentence| (short_hash(&sentence.mask), sentence.count))
            .collect(),
        sentences: sentences
            .list
            .iter()
            .map(|sentence| short_hash(&sentence.mask))
            .collect(),
        pictures: shown.into_iter().collect(),
        link_domains,
        file_types: Vec::new(),
        picture_sizes: Vec::new(),
        frame: None,
        is_complete: part.is_complete
            && sentences.is_complete
            && part.pictures.len() <= MAX_PARTS
            && part.links.len() <= MAX_PARTS,
    }
}

/// Everything that is compared goes into the key, also pictures, link domains
/// and files. The name of a text is a little wider than the match of the quiet
/// gate: a short line stands without the ones before it. Both keep "0 errors"
/// and "3 errors" apart, so no decision reaches from one to the other.
fn key_of(print: &TextPrint, sentences: &Sentences) -> TextKey {
    let party = match &print.party {
        Party::Organisation(id) => format!("o:{}", id.as_str()),
        Party::Person(address) => format!("p:{address}"),
    };
    let mut digest = Fields::new();
    digest.add("text 3");
    digest.add(match print.part {
        letter_core::AlternativeKind::Plain => "plain",
        letter_core::AlternativeKind::Html => "html",
    });
    digest.add(&party);
    digest.add(&print.subject_mask);
    let mut known = HashSet::new();
    let alone = sentences.list.iter().map(|sentence| &sentence.alone);
    digest.list(alone.filter(|mask| known.insert(*mask)));
    digest.list(pictures::names(&print.pictures));
    digest.list(print.link_domains.iter().cloned());
    digest.list(print.file_types.iter().cloned());
    TextKey(digest.finish())
}

/// Whether a text is close enough to a decided one to be brought forward, or
/// to be called a changed version of it. Never enough to lower a mail.
pub(crate) fn resembles(text: &TextPrint, decided: &TextPrint) -> bool {
    let has_words = decided.subject_mask.chars().any(char::is_alphabetic);
    if has_words && loosened(&text.subject_mask) == loosened(&decided.subject_mask) {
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

fn file_type(file: &Attachment) -> String {
    if !file.media_type.is_empty() && file.media_type != "application/octet-stream" {
        return file.media_type.clone();
    }
    let ending = file.name.rsplit_once('.').map_or("", |(_, ending)| ending);
    format!("file {}", within(ending, 10).to_lowercase())
}
