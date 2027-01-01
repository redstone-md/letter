//! Which letters a language has beyond ASCII, and which of them survive the
//! alphabets that programs write by mistake.

use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Alphabet {
    language: &'static str,
    letters: &'static str,
    /// A letter that must be left before words are shown again: without it,
    /// two ways to lose letters look the same, and one gives wrong words.
    proof: Option<char>,
}

/// Every language whose words come back right in 98 of 100 cases or more.
const ALPHABETS: [Alphabet; 6] = [
    Alphabet {
        language: "cs",
        letters: "áčďéěíňóřšťúůýž",
        proof: None,
    },
    Alphabet {
        language: "sk",
        letters: "áäčďéíĺľňóôŕšťúýž",
        proof: Some('ň'),
    },
    Alphabet {
        language: "pl",
        letters: "ąćęłńóśźż",
        proof: None,
    },
    Alphabet {
        language: "hu",
        letters: "áéíóöőúüű",
        proof: None,
    },
    Alphabet {
        language: "ro",
        letters: "ăâîșț",
        proof: None,
    },
    Alphabet {
        language: "tr",
        letters: "çğıöşüâîû",
        proof: None,
    },
];

/// Alphabets that programs write by mistake. Each has the letters that it
/// answers for, and gives a question mark for all others.
const MISTAKES: [fn(char) -> bool; 4] = [
    |_| false,
    |letter| u32::from(letter) <= 0xff,
    |letter| u32::from(letter) <= 0xff || "ŠŽšžŒœŸ".contains(letter),
    // The Chinese GBK knows the letters of Pinyin, and no capitals.
    |letter| "àáèéêìíòóùúüěńňāīōūǎǐǒǔ".contains(letter),
];
/// Old ones of Central Europe lack only the letters with a comma of Romanian.
const CENTRAL: &str = "ăâîĂÂÎ";

/// Whether a program that made this text could not write some letters at all.
pub fn may_lack_some(text: &str) -> bool {
    let has = |letter: fn(char) -> bool| {
        let mut letters = text
            .chars()
            .filter(|it| !it.is_ascii() && it.is_alphabetic());
        letters.all(letter)
    };
    MISTAKES.into_iter().any(has) || has(|letter| CENTRAL.contains(letter))
}

/// The letters that a program did not write, all of them in small letters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lost {
    pub small: BTreeSet<char>,
    /// Those whose capitals it did not write.
    pub capitals: BTreeSet<char>,
}

impl Lost {
    /// Whether a sign may stand for a letter at this place of a word.
    pub fn may_be(&self, at: usize, letter: char) -> bool {
        self.small.contains(&letter) || (at == 0 && self.capitals.contains(&letter))
    }
}

/// How many of a hundred letters beyond ASCII may belong to other languages,
/// as in a name.
const FOREIGN: usize = 3;

impl Alphabet {
    pub fn of(language: &str) -> Option<&'static Self> {
        ALPHABETS.iter().find(|it| it.language == language)
    }

    /// What a text lost, judged by what it still has, and whether that is sure.
    /// `None` when whoever wrote its letters could write all of them.
    pub fn lost_from(&self, text: &str) -> Option<(Lost, bool)> {
        let letters = text.chars().filter(|it| !it.is_ascii());
        let own = |letter: &char| self.letters.contains(self.letter(*letter));
        let left: BTreeSet<char> = letters.filter(own).collect();
        let mut lost = Lost::default();
        for writes in MISTAKES {
            if left.iter().all(|letter| writes(*letter)) {
                let lacks = |letter: &char| !writes(*letter);
                lost.small.extend(self.letters.chars().filter(lacks));
                let capital = |letter: &char| letter.to_uppercase().next();
                let lacks = |letter: &char| capital(letter).is_some_and(|it| !writes(it));
                lost.capitals.extend(self.letters.chars().filter(lacks));
            }
        }
        if self.language == "ro" && left.iter().all(|it| CENTRAL.contains(*it)) {
            lost.small.extend("șț".chars());
            lost.capitals.extend("șț".chars());
        }
        for letter in &left {
            let known = if letter.is_uppercase() {
                &mut lost.capitals
            } else {
                &mut lost.small
            };
            known.remove(&self.letter(*letter));
        }
        let is_proved = self.proof.is_none_or(|proof| left.contains(&proof));
        let is_any = !lost.small.is_empty() || !lost.capitals.is_empty();
        is_any.then_some((lost, !left.is_empty() && is_proved))
    }

    /// Whether a text is in this language, by its letters alone.
    pub fn writes(&self, text: &str) -> bool {
        let (mut own, mut foreign, mut is_marked) = (0, 0, false);
        for letter in self.beyond_ascii(text) {
            if self.letters.contains(letter) {
                own += 1;
                // Those of Latin-1 are in half of Europe.
                is_marked |= u32::from(letter) > 0xff;
            } else {
                foreign += 1;
            }
        }
        is_marked && foreign * 100 <= (own + foreign) * FOREIGN
    }

    fn beyond_ascii(&self, text: &str) -> impl Iterator<Item = char> {
        let letters = text.chars().filter(|it| !it.is_ascii());
        letters
            .filter(|it| it.is_alphabetic())
            .map(|it| self.letter(it))
    }

    /// The small letter as words are kept. Old Romanian keyboards gave a
    /// cedilla in place of the comma.
    pub fn letter(&self, letter: char) -> char {
        match small(letter) {
            'ş' if self.language == "ro" => 'ș',
            'ţ' if self.language == "ro" => 'ț',
            letter => letter,
        }
    }
}

/// The small letter, one for one.
pub fn small(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}
