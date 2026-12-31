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

/// Of the letters above, those that the Chinese GBK has.
const IN_GBK: &str = "áéěíňóúńü";
/// How many of a hundred letters beyond ASCII may belong to other languages,
/// as in a name.
const FOREIGN: usize = 3;

impl Alphabet {
    pub fn of(language: &str) -> Option<&'static Self> {
        ALPHABETS.iter().find(|it| it.language == language)
    }

    /// What a text lost, judged by what it still has, and whether that is sure.
    pub fn lost_from(&self, text: &str) -> (BTreeSet<char>, bool) {
        let all: BTreeSet<char> = self.letters.chars().collect();
        let left: BTreeSet<char> = self
            .beyond_ascii(text)
            .filter(|it| all.contains(it))
            .collect();
        let survives: [fn(char) -> bool; 3] = [
            |_| false,
            |letter| u32::from(letter) <= 0xff,
            |letter| IN_GBK.contains(letter),
        ];
        let mut lost = BTreeSet::new();
        for survives in survives {
            if left.iter().all(|letter| survives(*letter)) {
                lost.extend(all.iter().filter(|letter| !survives(**letter)));
            }
        }
        if lost.is_empty() {
            lost = all;
        }
        lost.retain(|letter| !left.contains(letter));
        let is_proved = self.proof.is_none_or(|proof| left.contains(&proof));
        (lost, !left.is_empty() && is_proved)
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
