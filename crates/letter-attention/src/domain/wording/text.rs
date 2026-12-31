//! A text in which the words of all lists were found once.

use std::{cell::OnceCell, collections::BTreeMap, ops::Range, sync::LazyLock};

use aho_corasick::AhoCorasick;

use super::{
    fold::Folded,
    lists::{Languages, List},
};

/// Finds the words of all lists in one pass.
struct Finder {
    automaton: AhoCorasick,
    /// For each word of the automaton, the lists that hold it.
    entries: Vec<Vec<Entry>>,
}

struct Entry {
    list: List,
    /// The place in its list, which decides what a pattern tries first.
    rank: usize,
    has_ending: bool,
    languages: Languages,
}

static FINDER: LazyLock<Finder> = LazyLock::new(|| {
    let mut words: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    for list in List::ALL {
        for (rank, word) in list.words().into_iter().enumerate() {
            words.entry(word.text).or_default().push(Entry {
                list,
                rank,
                has_ending: word.has_ending,
                languages: word.languages,
            });
        }
    }
    let automaton = AhoCorasick::new(words.keys()).expect("few words");
    Finder {
        automaton,
        entries: words.into_values().collect(),
    }
});

/// The words of some lists, to see at once whether a text has any of them.
#[derive(Debug)]
pub(crate) struct Words {
    automaton: AhoCorasick,
    /// For each word, whether any ending belongs to it.
    endings: Vec<bool>,
}

impl Words {
    pub fn of<const N: usize>(lists: [List; N]) -> Self {
        let words = lists.into_iter().flat_map(List::words);
        let (words, endings): (Vec<_>, _) = words.map(|word| (word.text, word.has_ending)).unzip();
        Self {
            automaton: AhoCorasick::new(words).expect("few words"),
            endings,
        }
    }

    /// Also within another word.
    pub fn stand_in(&self, text: &str) -> bool {
        self.automaton.is_match(&Folded::new(text).text)
    }

    /// Only as words of their own.
    pub fn are_said_in(&self, text: &str) -> bool {
        let text = Folded::new(text).text;
        let mut found = self.automaton.find_overlapping_iter(&text);
        found.any(|word| {
            let starts = !text[..word.start()]
                .chars()
                .next_back()
                .is_some_and(is_word);
            let ends = !text[word.end()..].chars().next().is_some_and(is_word);
            starts && (ends || self.endings[word.pattern()])
        })
    }
}

/// A word of a list, wherever it stands, also within another word.
#[derive(Debug, Clone, Copy)]
pub(super) struct Hit {
    pub start: usize,
    /// Without the "any ending".
    pub end: usize,
    pub has_ending: bool,
    pub languages: Languages,
    rank: usize,
}

type Hits = [Vec<Hit>; List::ALL.len()];

fn hits(text: &str) -> Hits {
    let folded = Folded::new(text);
    let mut hits: Hits = std::array::from_fn(|_| Vec::new());
    for found in FINDER.automaton.find_overlapping_iter(&folded.text) {
        let (start, end) = (folded.place(found.start()), folded.place(found.end()));
        for entry in &FINDER.entries[found.pattern()] {
            hits[entry.list as usize].push(Hit {
                start,
                end,
                has_ending: entry.has_ending,
                languages: entry.languages,
                rank: entry.rank,
            });
        }
    }
    for list in &mut hits {
        list.sort_unstable_by_key(|hit| (hit.start, hit.rank));
    }
    hits
}

pub(crate) struct Text<'t> {
    text: &'t str,
    hits: OnceCell<Hits>,
}

impl<'t> Text<'t> {
    pub fn new(text: &'t str) -> Self {
        Self {
            text,
            hits: OnceCell::new(),
        }
    }

    pub fn as_str(&self) -> &'t str {
        self.text
    }

    pub fn part(&self, range: Range<usize>) -> Part<'_> {
        Part {
            text: self,
            range: (range.start, range.end),
        }
    }

    pub fn all(&self) -> Part<'_> {
        self.part(0..self.text.len())
    }
}

/// A part of a text. For a pattern nothing stands around it.
#[derive(Clone, Copy)]
pub(crate) struct Part<'t> {
    text: &'t Text<'t>,
    range: (usize, usize),
}

impl<'t> Part<'t> {
    pub fn as_str(self) -> &'t str {
        &self.text.text[self.start()..self.end()]
    }

    /// Its place in the whole text.
    pub fn start(self) -> usize {
        self.range.0
    }

    pub fn end(self) -> usize {
        self.range.1
    }

    /// A smaller part, by its place in the whole text.
    pub fn part(self, range: Range<usize>) -> Self {
        self.text.part(range)
    }

    /// The words of a list that begin and end in this part.
    pub(super) fn hits(self, list: List) -> impl Iterator<Item = &'t Hit> {
        let hits = &self.text.hits.get_or_init(|| hits(self.text.text))[list as usize];
        let first = hits.partition_point(|hit| hit.start < self.start());
        let begin = hits[first..]
            .iter()
            .take_while(move |hit| hit.start < self.end());
        begin.filter(move |hit| hit.end <= self.end())
    }

    pub(super) fn sign_at(self, at: usize) -> Option<char> {
        self.text.text[at..self.end()].chars().next()
    }

    fn sign_before(self, at: usize) -> Option<char> {
        self.text.text[self.start()..at].chars().next_back()
    }

    pub(super) fn is_word_edge(self, at: usize) -> bool {
        let is_word = |sign: Option<char>| sign.is_some_and(is_word);
        is_word(self.sign_before(at)) != is_word(self.sign_at(at))
    }

    pub(super) fn is_line_start(self, at: usize) -> bool {
        at == self.start() || self.sign_before(at) == Some('\n')
    }

    pub(super) fn is_line_end(self, at: usize) -> bool {
        at == self.end() || self.sign_at(at) == Some('\n')
    }

    /// The words of a list in these languages, each with its ending and none
    /// within another word.
    pub fn words_of(self, list: List, languages: Languages) -> impl Iterator<Item = Range<usize>> {
        let hits = self.hits(list);
        let hits = hits.filter(move |hit| {
            hit.languages & languages != 0
                && self.is_word_edge(hit.start)
                && (hit.has_ending || self.is_word_edge(hit.end))
        });
        hits.map(move |hit| {
            let rest = self.part(hit.end..self.end()).as_str();
            hit.start..hit.end + rest.find(|sign| !is_word(sign)).unwrap_or(rest.len())
        })
    }

    /// Whether a word begins like one of this list.
    pub fn has_beginning_of(self, list: List) -> bool {
        self.hits(list).any(|hit| self.is_word_edge(hit.start))
    }

    /// The languages with a word of this list here, also within another: "zipcode".
    pub fn languages_with(self, list: List) -> Languages {
        self.hits(list)
            .fold(0, |languages, hit| languages | hit.languages)
    }

    /// The languages whose words of this list end a word here. What stands before
    /// them in the same word does not matter: "Chirpline-code", "Sicherheitscode".
    pub fn languages_of(self, list: List) -> Languages {
        self.hits(list)
            .filter(|hit| hit.has_ending || self.is_word_edge(hit.end))
            .fold(0, |languages, hit| languages | hit.languages)
    }
}

/// `\w`
pub(crate) fn is_word(sign: char) -> bool {
    if sign.is_ascii() {
        return sign.is_ascii_alphanumeric() || sign == '_';
    }
    // Not `is_alphabetic`, which knows newer letters than the patterns do.
    regex_syntax::is_word_character(sign)
}
