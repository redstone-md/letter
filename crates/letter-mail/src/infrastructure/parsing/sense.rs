//! How much sense the words of a text make in the languages of Europe, judged
//! by their letters beyond ASCII.

use mail_parser::Charset;

/// The small letters beyond ASCII of each language. Faroese is left out, because
/// "Dvoøák" fits it. The detector knows its letters.
const ALPHABETS: [&str; 25] = [
    "áčďéěíňóřšťúůýž",
    "áäčďéíĺľňóôŕšťúýž",
    "ąćęłńóśźż",
    "áéíóöőúüű",
    "ăâîşţ",
    "ăâîșț",
    "čćšžđ",
    "äöüßéëè",
    "àâæçéèêëîïôœùûüÿ",
    "áéíñóúüïç",
    "àçèéíïòóúü",
    "àèéìíîòóùú",
    "áâãàçéêíóôõúü",
    "áéëíïóöúüèê",
    "æøåéèêóòôü",
    "åäöéüàšž",
    "áðéíóúýþæö",
    "çë",
    "áéíóú",
    "çğıöşüâîû",
    "ąčęėįšųūž",
    "āčēģīķļņšūž",
    "äöõüšž",
    "ċġħżàèìòù",
    "âêîôûŵŷäëïöü",
];
/// Of a hundred words with such letters in a language, some are foreign names.
const FITTING: usize = 95;
/// So many words in several languages are no longer a few names, and so many of
/// a hundred must be foreign then.
const MANY: [(usize, usize); 2] = [(8, 50), (20, 25)];
/// A letter in an unusual place may be a rare word, but not twice.
const ODD: usize = 2;
/// Signs that end up beside letters when a letter was read as a sign.
const TORN: &str = "¹¾¼¶±©®¥¦¬¡£³¿º";
/// Signs that may stand inside of a word.
const INSIDE: &str = "'’´·\u{ad}\u{a0}";

/// A text in one of its possible readings.
#[derive(Debug, Default)]
pub(super) struct Sense {
    /// Letters beyond ASCII, and signs inside of words.
    pub letters: usize,
    /// Words that have some.
    words: usize,
    /// Of these, such as no language writes, and bytes without a letter.
    impossible: usize,
    /// Of these, such as the language of most others does not write.
    foreign: usize,
    /// Letters and signs in unusual places.
    odd: usize,
}

impl Sense {
    /// Of a text whose words may be quoted from any language.
    pub fn of(text: &str) -> Self {
        Self::within(text, |_| true)
    }

    /// Of bytes in a character set that somebody chose for his language.
    pub fn read(bytes: &[u8], charset: Charset) -> Self {
        let all: Vec<u8> = (0x80..=0xff).collect();
        let all = charset.decode(&all);
        let has = |alphabet: &str| alphabet.chars().all(|letter| all.contains(letter));
        Self::within(&charset.decode(bytes), has)
    }

    fn within(text: &str, has: impl Fn(&str) -> bool) -> Self {
        let mut sense = Self::default();
        let alphabets: Vec<&str> = ALPHABETS.into_iter().filter(|it| has(it)).collect();
        let mut written = [0_usize; ALPHABETS.len()];
        for word in words(text) {
            let letters = word.iter().filter(|it| !it.is_ascii()).count();
            sense.letters += letters;
            sense.words += 1;
            sense.odd += usize::from(is_odd(&word));
            let mut is_possible = false;
            for (alphabet, count) in alphabets.iter().zip(&mut written) {
                if writes(alphabet, &word) {
                    *count += 1;
                    is_possible = true;
                }
            }
            sense.impossible += usize::from(!is_possible);
        }
        sense.foreign = sense.words - written.into_iter().max().unwrap_or_default();
        sense.impossible += text.matches(is_missing).count();
        sense.odd += torn_signs(text);
        sense
    }

    /// Whether nearly all words can belong to one language.
    pub fn is_language(&self) -> bool {
        (self.words - self.foreign) * 100 >= self.words * FITTING
    }

    /// Whether these cannot be the words that somebody wrote.
    pub fn is_nonsense(&self) -> bool {
        let are_many =
            |(words, share)| self.words >= words && self.foreign * 100 > self.words * share;
        self.impossible > 0 || self.odd >= ODD || MANY.into_iter().any(are_many)
    }

    /// The smaller, the better.
    pub fn doubts(&self) -> (usize, usize) {
        (self.impossible * 2 + self.foreign, self.odd)
    }
}

/// The words with letters beyond ASCII, in small letters.
fn words(text: &str) -> impl Iterator<Item = Vec<char>> {
    let mut signs = text.chars().peekable();
    std::iter::from_fn(move || {
        loop {
            let mut word: Vec<char> = Vec::new();
            while let Some(sign) = signs.next() {
                let is_inside = !word.is_empty()
                    && !sign.is_ascii()
                    && !INSIDE.contains(sign)
                    && signs.peek().is_some_and(|next| is_letter(*next));
                if is_letter(sign) || is_inside {
                    word.extend(sign.to_lowercase().next());
                } else if !word.is_empty() {
                    break;
                }
            }
            if word.is_empty() {
                return None;
            }
            if word.iter().any(|it| !it.is_ascii()) {
                return Some(word);
            }
        }
    })
}

fn is_letter(sign: char) -> bool {
    sign.is_alphabetic() && !"ªº".contains(sign)
}

fn writes(alphabet: &str, word: &[char]) -> bool {
    word.iter().enumerate().all(|(at, letter)| {
        let next = word.get(at + 1).copied();
        letter.is_ascii() || (alphabet.contains(*letter) && can_stand(alphabet, at, *letter, next))
    })
}

/// Places where no language puts a letter, but the wrong character set does.
fn can_stand(alphabet: &str, at: usize, letter: char, next: Option<char>) -> bool {
    match letter {
        // Italian and French put them last: "lunedì", "où".
        'ì' | 'ù' => next.is_none(),
        // "aðý" is a Turkish "ağı".
        'ð' => at > 0 && next != Some('ý'),
        'æ' => at > 0 || next != Some('e'),
        'þ' => next.is_some(),
        // "irmã", "irmãs", "mãe", "pão".
        'ã' => next.is_none_or(|next| "eos".contains(next)),
        // "ações" in Portuguese. Estonian has no other rule than this.
        'õ' => next == Some('e') || (alphabet.contains('ä') && next.is_some()),
        'ñ' => next.is_some_and(|next| "aeiouáéíóú".contains(next)),
        _ => true,
    }
}

/// A byte that means nothing in a character set.
fn is_missing(sign: char) -> bool {
    matches!(sign, '\u{80}'..='\u{9f}' | char::REPLACEMENT_CHARACTER)
}

/// Places where a letter is rare in its own language and common in the one that
/// was read wrongly.
fn is_odd(word: &[char]) -> bool {
    word.iter().enumerate().any(|(at, letter)| match letter {
        // No word begins like "èasto", but many Czech ones with "ča".
        'è' => at == 0 && word.get(1).is_some_and(|next| "aeiouáéíìù".contains(*next)),
        // "íþrótt", beside a Turkish "ş".
        'þ' => at > 0,
        // Estonian has it in the first syllable. Hungarian has "ő" anywhere.
        'õ' => at > 2 && word.get(at + 1) != Some(&'e'),
        // "dû", beside a Hungarian "ű".
        'û' => at > 2 && at + 1 == word.len(),
        _ => false,
    })
}

fn torn_signs(text: &str) -> usize {
    let mut before = ' ';
    let mut torn = 0;
    for sign in text.chars() {
        let is_torn = (TORN.contains(sign) && is_letter(before))
            || (is_letter(sign) && TORN.contains(before));
        torn += usize::from(is_torn);
        before = sign;
    }
    torn
}
