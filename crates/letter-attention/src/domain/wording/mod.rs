//! Patterns whose word lists are looked up instead of searched.
//!
//! A phrase such as "your *sign-in* *code* is *number*" takes the words of all
//! languages. As a plain regular expression it is thousands of branches long,
//! outgrows its cache and is tried anew at every letter. Here one automaton finds
//! the words of all lists once in a text, and a pattern only asks where they
//! stand. A pattern gives the same matches as the `regex` crate would with the
//! words written out, in time linear in the text.

mod fold;
mod lists;
mod program;
mod search;
mod text;

use std::ops::Range;

pub(crate) use self::{
    lists::{EVERY_LANGUAGE, Languages, List},
    text::{Part, Text, Words, is_word},
};
use self::{program::Program, search::Search};

/// A pattern in the notation of the `regex` crate, in which a `List` stands as
/// one more element. Capitals do not matter in the words of the lists. Elsewhere
/// the pattern has to say so, and only for letters: to find the capitals of a class
/// such as `\S` takes milliseconds.
#[derive(Debug)]
pub(crate) struct Phrase(Program);

/// Where a phrase stands in the text, and its named groups.
pub(crate) struct Found<'p> {
    program: &'p Program,
    places: Vec<Option<usize>>,
}

impl Phrase {
    pub fn new(pattern: &str) -> Self {
        Self(Program::new(pattern).expect("constant pattern"))
    }

    pub fn is_match(&self, part: Part<'_>) -> bool {
        self.is_match_in(part, EVERY_LANGUAGE)
    }

    /// Only the words of these languages count.
    pub fn is_match_in(&self, part: Part<'_>, languages: Languages) -> bool {
        Search::new(&self.0, part, languages).next().is_some()
    }

    /// Every match, none within another, from left to right.
    pub fn find_iter<'p>(&'p self, part: Part<'p>) -> impl Iterator<Item = Found<'p>> {
        self.find_iter_in(part, EVERY_LANGUAGE)
    }

    /// Only the matches that begin at these places, which are asked for in order.
    pub fn find_iter_from<'p>(
        &'p self,
        part: Part<'p>,
        may_begin: impl FnMut(usize) -> bool,
    ) -> impl Iterator<Item = Found<'p>> {
        let mut search = Search::new(&self.0, part, EVERY_LANGUAGE);
        search.keep_beginnings(may_begin);
        self.found(search)
    }

    pub fn find_iter_in<'p>(
        &'p self,
        part: Part<'p>,
        languages: Languages,
    ) -> impl Iterator<Item = Found<'p>> {
        self.found(Search::new(&self.0, part, languages))
    }

    fn found<'p>(&'p self, search: Search<'p>) -> impl Iterator<Item = Found<'p>> {
        search.map(|places| Found {
            program: &self.0,
            places,
        })
    }

    pub fn find<'p>(&'p self, part: Part<'p>) -> Option<Found<'p>> {
        self.find_iter(part).next()
    }
}

impl Found<'_> {
    /// Its place in the whole text.
    pub fn range(&self) -> Range<usize> {
        self.group(0).expect("a match has a place")
    }

    pub fn name(&self, name: &str) -> Option<Range<usize>> {
        self.group(self.program.group(name)?)
    }

    fn group(&self, index: usize) -> Option<Range<usize>> {
        let (from, until) = (self.places[2 * index]?, self.places[2 * index + 1]?);
        Some(from..until)
    }
}

#[cfg(test)]
mod tests {
    use regex::{Regex, RegexBuilder};

    use super::*;

    /// The words of the lists stand in the pattern instead.
    fn written_out(pattern: &str) -> Regex {
        let mut pattern = pattern.to_owned();
        for list in List::ALL {
            pattern = pattern.replace(&list.pattern(), &list.written_out());
        }
        let mut builder = RegexBuilder::new(&pattern);
        // The words of all languages are many.
        builder.size_limit(1 << 28).build().expect("a pattern")
    }

    #[test]
    fn a_phrase_matches_what_its_expression_does() {
        let (code, whole, is) = (List::Code, List::Whole, List::Is);
        let (auth, sent, place) = (List::SignIn, List::Sent, List::Place);
        let patterns = [
            format!(
                r"(?:\b{auth}(?:[\s'’-]+[\w-]+){{0,3}}?[\s'’-]+\b{code}|(?:^|[.!?\n]\s*){code}|\b{whole})\s*(?:\b(?P<is>{is})\s*:?|[:—–-])?\s*(?P<number>\d{{4,8}})\b"
            ),
            format!(r"(?m)^(?P<number>(?-i:[A-Z]{{1,3}})-\d+)\s+(?:\w*{code}|{place})[.!]?$"),
            format!(r"\b(?:{sent}|{auth}|{place})\b"),
            format!(r"{code}|{whole}|(?:{is})+?\s"),
        ];
        let texts = [
            "Your sign-in code is 482913. Sent to: 4829. CODE:739201, code 12345678",
            "Код подтверждения: 482913\nG-482913 codes\nВаш КОД — 4829 действует",
            "DEIN BESTÄTIGUNGSCODE LAUTET 482913! Doğrulama kodunuz: 4829\n\nk\u{212a}od",
            "one-time-passcode’s code-482913 kód: 4829 ο κωδικόΣ σας είναι 4829 ſent to",
            "locker locker, pickup; код для входа 48291345 и код 482 913 é kóde\u{301}",
            "",
            "4829",
        ];
        for pattern in &patterns {
            let (phrase, regex) = (Phrase::new(pattern), written_out(pattern));
            for text in texts {
                // A part may begin within a word.
                for from in text.char_indices().map(|(at, _)| at).step_by(7) {
                    let expected: Vec<_> = regex
                        .captures_iter(&text[from..])
                        .map(|found| {
                            let place =
                                |group: regex::Match<'_>| from + group.start()..from + group.end();
                            let named = |name| found.name(name).map(place);
                            (
                                place(found.get(0).expect("all")),
                                named("is"),
                                named("number"),
                            )
                        })
                        .collect();
                    let text = Text::new(text);
                    let found: Vec<_> = phrase
                        .find_iter(text.part(from..text.as_str().len()))
                        .map(|found| (found.range(), found.name("is"), found.name("number")))
                        .collect();
                    assert_eq!(found, expected, "{pattern} in {:?}", &text.as_str()[from..]);
                }
            }
        }
    }
}
