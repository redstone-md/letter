//! Letters and small words that settle what statistics take for a neighbour.

use crate::model::language::Language;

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
/// The same without accents, which statistics take for Slovene or Croatian.
/// Two of them settle it.
const PLAIN_CZECH: [&str; 10] = [
    "jsme", "jsem", "jste", "jsou", "neni", "nebo", "pokud", "ktery", "jeste", "protoze",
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
/// Signs that stand for a syllable or a word, in writing that parts no words.
const SPACELESS: [std::ops::RangeInclusive<char>; 6] = [
    '\u{e00}'..='\u{eff}',
    '\u{1000}'..='\u{109f}',
    '\u{1780}'..='\u{17ff}',
    '\u{3040}'..='\u{30ff}',
    '\u{3400}'..='\u{9fff}',
    '\u{20000}'..='\u{3ffff}',
];
/// So many of them are more than the name of a person.
const SPACELESS_SENTENCE: usize = 5;

/// Whether words hold a sentence without spaces: "您的服务器将被暂停".
pub(super) fn is_spaceless(words: &[&str]) -> bool {
    let signs = words.iter().flat_map(|word| word.chars());
    let spaceless = signs.filter(|sign| SPACELESS.iter().any(|row| row.contains(sign)));
    spaceless.take(SPACELESS_SENTENCE).count() == SPACELESS_SENTENCE
}

/// Whether most words are single letters: "I h r  K o n t o". Such letters are
/// words in some languages, but nobody writes with them alone.
pub(super) fn is_spelled_out<'a>(words: impl Iterator<Item = &'a str>) -> bool {
    let (mut single, mut all) = (0, 0);
    for word in words {
        all += 1;
        single += usize::from(word.chars().nth(1).is_none());
    }
    single * 2 > all
}

/// Judges by letters and words that the neighbouring languages do not have.
pub(super) fn by_signs(text: &str) -> Option<Language> {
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

pub(super) fn is_plain_czech(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|sign: char| !sign.is_alphabetic()).collect();
    let known = PLAIN_CZECH.iter().filter(|word| words.contains(word));
    text.is_ascii() && known.count() > 1
}

/// Russian and Ukrainian differ in letters that the other one does not have.
pub(super) fn by_letters(text: &str, guess: Language) -> Language {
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
