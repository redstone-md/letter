//! Which language a text is written in.

mod words;

use letter_core::{MessageContent, SectionKind};
use whatlang::{Info, Lang, Script, detect};

use self::words::{CZECH, ENGLISH, PLAIN_CZECH, RUSSIAN, SHORT_ANSWERS, UKRAINIAN};
use crate::model::finding::Language;

/// Letters without which a guess is worthless.
const SHORTEST: usize = 25;
/// A paragraph of this many letters in a foreign language is not a name or a
/// quotation: the rules did not understand the mail.
const PARAGRAPH: usize = 160;
/// With fewer letters nothing is certain.
const SENTENCE: usize = 60;
const EXAMINED: usize = 6_000;
/// `whatlang` calls short texts unreliable even when it is right about them.
const SURE: f64 = 0.35;

/// What a text is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    In(Language),
    /// Certainly another language, or a whole paragraph of it.
    Foreign,
    /// Too short, or nothing that anybody could tell.
    Unsure,
}

impl Written {
    fn or_unsure(language: Option<Language>) -> Self {
        language.map_or(Self::Unsure, Self::In)
    }
}

pub fn language_of(content: &MessageContent) -> Written {
    let mut paragraphs = Vec::new();
    for alternative in &content.alternatives {
        let own = alternative.pieces(SectionKind::Newest);
        let words: Vec<String> = own
            .flat_map(|(_, piece)| piece.split("\n\n"))
            .map(words)
            .collect();
        if letters(&words) > letters(&paragraphs) {
            paragraphs = words;
        }
    }
    if letters(&paragraphs) < PARAGRAPH {
        paragraphs.push(words(&content.subject));
    }
    if let Some(language) = short_answer(content) {
        return Written::In(language);
    }
    if letters(&paragraphs) < SHORTEST {
        return Written::Unsure;
    }
    let mut whole = paragraphs.join(" ");
    whole.truncate(whole.floor_char_boundary(EXAMINED));
    let is_foreign = |text: &String| {
        letters(std::slice::from_ref(text)) >= PARAGRAPH
            && detect(text).is_some_and(|info| info.is_reliable() && known(&info).is_none())
            && !is_plain_czech(text)
    };
    if paragraphs.iter().take(200).any(is_foreign) {
        return Written::Foreign;
    }
    let guess = detect(&whole);
    if let Some(info) = guess
        .as_ref()
        .filter(|info| info.is_reliable() || info.confidence() >= SURE)
        && letters(&paragraphs) >= PARAGRAPH
    {
        let plain = || is_plain_czech(&whole).then_some(Language::Czech);
        let language = known(info)
            .map(|language| by_letters(&whole, language))
            .or_else(plain)
            .or_else(|| by_signs(&whole));
        return match language {
            None if info.is_reliable() => Written::Foreign,
            language => Written::or_unsure(language),
        };
    }
    // Statistics take short Russian for Bulgarian and short English for
    // anything, while a single letter or a few small words settle it.
    let language = by_signs(&whole).or_else(|| {
        let is_enough =
            |info: &Info| info.is_reliable() || matches!(info.lang(), Lang::Ces | Lang::Rus);
        known(guess.as_ref().filter(|info| is_enough(info))?)
    });
    // Statistics know a short text of another script or family well, but not
    // Russian among its neighbours.
    let is_foreign = |info: &Info| {
        info.is_reliable() && known(info).is_none() && info.script() != Script::Cyrillic
    };
    match language {
        None if letters(&paragraphs) >= SENTENCE && guess.as_ref().is_some_and(is_foreign) => {
            Written::Foreign
        }
        language => Written::or_unsure(language),
    }
}

/// "Ok, thanks!" is too short for statistics, and every word of it is known.
fn short_answer(content: &MessageContent) -> Option<Language> {
    let own: Vec<String> = content
        .alternatives
        .iter()
        .flat_map(|alternative| alternative.pieces(SectionKind::Newest))
        .map(|(_, piece)| piece.to_lowercase())
        .collect();
    if letters(&own) >= SHORTEST {
        return None;
    }
    let words: Vec<&str> = own
        .iter()
        .flat_map(|text| text.split(|sign: char| !sign.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .collect();
    let known = SHORT_ANSWERS
        .iter()
        .find(|(_, answers)| words.iter().all(|word| answers.contains(word)));
    known
        .filter(|_| !words.is_empty())
        .map(|(language, _)| *language)
}

/// Judges by letters and words that the neighbouring languages do not have.
fn by_signs(text: &str) -> Option<Language> {
    let text = text.to_lowercase();
    let has = |signs: &str| text.contains(|sign| signs.contains(sign));
    // Bulgarian has the soft sign only before "о".
    let has_soft_sign = || {
        text.match_indices('ь')
            .any(|(index, sign)| !text[index + sign.len()..].starts_with('о'))
    };
    if has("іїєґ") {
        return (!has("ыэъёў")).then_some(Language::Ukrainian);
    }
    let words: Vec<&str> = text
        .split(|sign: char| !sign.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    if !has("ыэёъ") && words.iter().any(|word| UKRAINIAN.contains(word)) {
        return Some(Language::Ukrainian);
    }
    let says_russian = words.iter().any(|word| RUSSIAN.contains(word));
    if has("ыэё") || has_soft_sign() || says_russian {
        return Some(Language::Russian);
    }
    if has("ěřů") || words.iter().any(|word| CZECH.contains(word)) {
        return Some(Language::Czech);
    }
    let english = words.iter().filter(|word| ENGLISH.contains(word)).count();
    (text.is_ascii() && english > 0 && english * 7 >= words.len()).then_some(Language::English)
}

fn is_plain_czech(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|sign: char| !sign.is_alphabetic()).collect();
    let known = PLAIN_CZECH.iter().filter(|word| words.contains(word));
    text.is_ascii() && known.count() > 1
}

/// The text without links, addresses and numbers.
fn words(paragraph: &str) -> String {
    let is_word =
        |word: &&str| !word.contains(['@', '/', '_']) && word.contains(char::is_alphabetic);
    let kept: Vec<&str> = paragraph.split_whitespace().filter(is_word).collect();
    kept.join(" ")
}

fn letters(paragraphs: &[String]) -> usize {
    paragraphs
        .iter()
        .map(|text| text.chars().filter(|sign| sign.is_alphabetic()).count())
        .sum()
}

fn known(info: &Info) -> Option<Language> {
    match info.lang() {
        Lang::Rus => Some(Language::Russian),
        Lang::Ukr => Some(Language::Ukrainian),
        Lang::Ces => Some(Language::Czech),
        Lang::Eng => Some(Language::English),
        _ => None,
    }
}

/// Russian and Ukrainian differ in letters that the other one does not have.
fn by_letters(text: &str, guess: Language) -> Language {
    let count = |signs: &str| text.chars().filter(|sign| signs.contains(*sign)).count();
    match guess {
        Language::Russian | Language::Ukrainian => {
            let ukrainian = count("іїєґІЇЄҐ");
            let russian = count("ыэъёЫЭЪЁ");
            match ukrainian.cmp(&russian) {
                std::cmp::Ordering::Greater => Language::Ukrainian,
                std::cmp::Ordering::Less => Language::Russian,
                std::cmp::Ordering::Equal => guess,
            }
        }
        _ => guess,
    }
}
