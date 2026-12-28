//! Which language a text is written in.

use letter_core::{MessageContent, SectionKind};
use whatlang::{Info, Lang, detect};

use crate::model::finding::Language;

/// Letters without which a guess is worthless.
const SHORTEST: usize = 25;
/// A paragraph of this many letters in a foreign language is not a name or a
/// quotation: the rules did not understand the mail.
const PARAGRAPH: usize = 160;
const EXAMINED: usize = 6_000;
/// Small English words that are no words in Czech, Polish, German or Dutch.
const ENGLISH: [&str; 30] = [
    "and", "are", "be", "been", "can", "did", "for", "from", "has", "have", "how", "if", "it",
    "me", "my", "not", "of", "our", "please", "thank", "thanks", "that", "the", "this", "we",
    "what", "will", "with", "you", "your",
];
/// Small Czech words that Slovak and Polish write differently.
const CZECH: [&str; 9] = [
    "jsme", "jsem", "jste", "jsou", "není", "nebo", "pokud", "díky", "který",
];
/// Small Ukrainian words that are no words in Russian.
const UKRAINIAN: [&str; 14] = [
    "як",
    "що",
    "щоб",
    "бо",
    "чи",
    "від",
    "ось",
    "але",
    "або",
    "це",
    "цей",
    "якщо",
    "ще",
    "добрий",
];
/// `whatlang` calls short texts unreliable even when it is right about them.
const SURE: f64 = 0.35;

/// `None` when the text is too short or not in one of the four languages.
pub fn language_of(content: &MessageContent) -> Option<Language> {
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
    if letters(&paragraphs) < SHORTEST {
        return None;
    }
    let mut whole = paragraphs.join(" ");
    whole.truncate(whole.floor_char_boundary(EXAMINED));
    let is_foreign = |text: &String| {
        letters(std::slice::from_ref(text)) >= PARAGRAPH
            && detect(text).is_some_and(|info| info.is_reliable() && known(&info).is_none())
    };
    if paragraphs.iter().take(200).any(is_foreign) {
        return None;
    }
    let guess = detect(&whole);
    if let Some(info) = guess
        .as_ref()
        .filter(|info| info.is_reliable() || info.confidence() >= SURE)
        && letters(&paragraphs) >= PARAGRAPH
    {
        return known(info).map(|language| by_letters(&whole, language));
    }
    // Statistics take short Russian for Bulgarian and short English for
    // anything, while a single letter or a few small words settle it.
    by_signs(&whole).or_else(|| {
        let is_enough =
            |info: &Info| info.is_reliable() || matches!(info.lang(), Lang::Ces | Lang::Rus);
        known(&guess.filter(is_enough)?)
    })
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
    if has("ыэё") || has_soft_sign() {
        return Some(Language::Russian);
    }
    if has("ěřů") || words.iter().any(|word| CZECH.contains(word)) {
        return Some(Language::Czech);
    }
    let english = words.iter().filter(|word| ENGLISH.contains(word)).count();
    (text.is_ascii() && english > 0 && english * 7 >= words.len()).then_some(Language::English)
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
