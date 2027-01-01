//! The phrases of `words/spam/`, found in one pass.

use std::{collections::BTreeMap, sync::LazyLock};

use aho_corasick::AhoCorasick;
use unicode_normalization::UnicodeNormalization;

use crate::{
    domain::demand::plain,
    model::{
        language::{Language, with_languages},
        spam::Offer,
    },
};

/// The parts of a phrase stand within so many bytes. Farther apart they belong
/// to different news of a digest.
const NEAR: usize = 700;

macro_rules! embed {
    ($($name:ident $code:literal),* $(,)?) => {
        fn list(language: Language) -> &'static str {
            match language {
                $(Language::$name => {
                    include_str!(concat!("../../../words/spam/", $code, ".toml"))
                }),*
            }
        }
    };
}
with_languages!(embed);

struct Phrases {
    automaton: AhoCorasick,
    /// For each phrase its offer and the places of its parts in the automaton.
    phrases: Vec<(Offer, Vec<usize>)>,
}

static PHRASES: LazyLock<Phrases> = LazyLock::new(|| {
    let lists = Language::ALL.map(list);
    Phrases::of(lists).expect("the word lists are part of the program")
});

impl Phrases {
    fn of<'a>(lists: impl IntoIterator<Item = &'a str>) -> Result<Self, toml::de::Error> {
        let mut parts: BTreeMap<String, usize> = BTreeMap::new();
        let mut phrases = Vec::new();
        for list in lists {
            let offers: BTreeMap<Offer, Vec<String>> = toml::from_str(list)?;
            for (offer, written) in offers {
                for phrase in written {
                    let ids = phrase.split(" + ").map(|part| {
                        let next = parts.len();
                        *parts.entry(format!(" {}", spaced(part))).or_insert(next)
                    });
                    phrases.push((offer, ids.collect()));
                }
            }
        }
        let mut ordered: Vec<_> = parts.into_iter().collect();
        ordered.sort_by_key(|(_, id)| *id);
        let ordered = ordered.into_iter().map(|(part, _)| part);
        let automaton = AhoCorasick::new(ordered).expect("few words");
        Ok(Self { automaton, phrases })
    }

    fn offers(&self, text: &str) -> Vec<Offer> {
        let text = format!(" {}", spaced(text));
        let mut places = vec![Vec::new(); self.automaton.patterns_len()];
        for found in self.automaton.find_overlapping_iter(&text) {
            places[found.pattern().as_usize()].push(found.start());
        }
        let is_near = |part: &usize, start: usize| {
            let mut others = places[*part].iter();
            others.any(|other| other.abs_diff(start) <= NEAR)
        };
        let is_said = |parts: &[usize]| {
            let (first, others) = parts.split_first().expect("a phrase has a part");
            let mut starts = places[*first].iter();
            starts.any(|start| others.iter().all(|part| is_near(part, *start)))
        };
        let said = self.phrases.iter().filter(|(_, parts)| is_said(parts));
        said.map(|(offer, _)| *offer).collect()
    }
}

/// Everything that the text offers, in any language.
pub(super) fn offers(text: &str) -> Vec<Offer> {
    PHRASES.offers(text)
}

/// Plain words with one space between them, also those in the bold or wide
/// letters of mathematics and East Asia.
fn spaced(text: &str) -> String {
    let text: String = text.nfkc().collect();
    let text = plain(&text);
    let words = text.split(|sign: char| !sign.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// A part of few letters stands in too many words.
    #[test]
    fn every_language_names_the_offers_in_words_long_enough() {
        for language in Language::ALL {
            let offers: BTreeMap<Offer, Vec<String>> =
                toml::from_str(list(language)).expect("a list");
            assert!(offers.len() >= 12, "{language:?} has {}", offers.len());
            let mut known = HashSet::new();
            for phrase in offers.into_values().flatten() {
                let letters = spaced(&phrase).chars().count();
                assert!(letters >= 5, "{language:?}: {phrase}");
                assert!(known.insert(phrase.clone()), "{language:?} twice: {phrase}");
            }
        }
    }

    #[test]
    fn parts_of_a_phrase_stand_near_each_other() {
        let list = r#"loan = ["loan + no credit check"]"#;
        let phrases = Phrases::of([list]).expect("a list");
        let said = "A loan for you. No credit check!";
        let apart = format!(
            "A loan for you. {} No credit check!",
            "Other news. ".repeat(80)
        );

        assert_eq!(phrases.offers(said), [Offer::Loan]);
        assert!(phrases.offers(&apart).is_empty());
    }
}
