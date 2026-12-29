//! The lists of `words/states.toml`, ready for searching.

use std::{collections::HashMap, sync::LazyLock};

use serde::Deserialize;

use crate::{
    domain::{
        demand::{
            Compiler, Lexicon, Packs, Phrases, Reach, Sets, Span, Text, WordIndex, WordLists,
        },
        language::Heard,
    },
    model::{incident::Topic, language::Language},
};

static WORDS: LazyLock<StateWords> = LazyLock::new(|| {
    StateWords::build(include_str!("../../../words/states.toml"))
        .expect("the word lists are part of the program")
});

/// `words/states.toml` is written in these languages, whatever else a mail
/// is written in.
static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let heard = Heard {
        packs: vec![
            Language::English,
            Language::Russian,
            Language::Ukrainian,
            Language::Czech,
        ],
        ..Heard::default()
    };
    Lexicon::new(&Packs::shared(), &heard)
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    sets: Sets,
    attack: Pair,
    outage: Pair,
    check: Pair,
    common: Common,
    label: Labels,
    notes: Notes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    trouble: Vec<String>,
    normal: Vec<String>,
    about: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Common {
    normal: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Labels {
    attack_trouble: Vec<String>,
    outage_trouble: Vec<String>,
    trouble: Vec<String>,
    normal: Vec<String>,
    normal_apart: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Notes {
    condition: Vec<String>,
    earlier: Vec<String>,
    denial: Vec<String>,
    absence: Vec<String>,
    no_end: Vec<String>,
    relapse: Vec<String>,
    nearly: Vec<String>,
    turn: Vec<String>,
    aside: Vec<String>,
    source: Vec<String>,
    target: Vec<String>,
    part: Vec<String>,
    filler: Vec<String>,
}

pub struct TopicWords {
    pub topic: Topic,
    pub trouble: Phrases,
    pub normal: Phrases,
    about: Phrases,
}

/// What each list is for stands in the file.
pub struct StateWords {
    index: WordIndex,
    lists: WordLists,
    pub topics: [TopicWords; 3],
    pub common_normal: Phrases,
    pub label_attack: Phrases,
    pub label_outage: Phrases,
    pub label_trouble: Phrases,
    pub label_normal: Phrases,
    pub label_normal_apart: Phrases,
    pub condition: Phrases,
    pub earlier: Phrases,
    pub denial: Phrases,
    pub absence: Phrases,
    pub no_end: Phrases,
    pub relapse: Phrases,
    pub nearly: Phrases,
    pub turn: Phrases,
    pub aside: Phrases,
    pub source: Phrases,
    pub target: Phrases,
    pub part: Phrases,
    pub filler: Phrases,
}

impl StateWords {
    pub fn shared() -> &'static Self {
        &WORDS
    }

    pub fn lexicon() -> &'static Lexicon {
        &LEXICON
    }

    fn build(file: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file: File = toml::from_str(file)?;
        let mut index = WordIndex::default();
        let mut lists = WordLists::default();
        let (endings, spelling, initials) = Default::default();
        let mut compiler = Compiler {
            sets: &file.sets,
            endings: &endings,
            spelling: &spelling,
            initials: &initials,
            index: &mut index,
            lists: &mut lists,
            ready: HashMap::new(),
            known: HashMap::new(),
        };
        let mut list = |patterns: &[String]| {
            let compiled = patterns
                .iter()
                .map(|pattern| compiler.compile(pattern, Reach::Sentence));
            let programs = compiled.collect::<Result<_, _>>()?;
            Ok::<_, Box<dyn std::error::Error>>(Phrases::new(programs, compiler.lists))
        };
        let mut topic = |topic, pair: &Pair| {
            Ok::<_, Box<dyn std::error::Error>>(TopicWords {
                topic,
                trouble: list(&pair.trouble)?,
                normal: list(&pair.normal)?,
                about: list(&pair.about)?,
            })
        };
        let topics = [
            topic(Topic::Attack, &file.attack)?,
            topic(Topic::Outage, &file.outage)?,
            topic(Topic::Check, &file.check)?,
        ];
        let notes = &file.notes;
        let mut words = Self {
            topics,
            common_normal: list(&file.common.normal)?,
            label_attack: list(&file.label.attack_trouble)?,
            label_outage: list(&file.label.outage_trouble)?,
            label_trouble: list(&file.label.trouble)?,
            label_normal: list(&file.label.normal)?,
            label_normal_apart: list(&file.label.normal_apart)?,
            condition: list(&notes.condition)?,
            earlier: list(&notes.earlier)?,
            denial: list(&notes.denial)?,
            absence: list(&notes.absence)?,
            no_end: list(&notes.no_end)?,
            relapse: list(&notes.relapse)?,
            nearly: list(&notes.nearly)?,
            turn: list(&notes.turn)?,
            aside: list(&notes.aside)?,
            source: list(&notes.source)?,
            target: list(&notes.target)?,
            part: list(&notes.part)?,
            filler: list(&notes.filler)?,
            lists: WordLists::default(),
            index: WordIndex::default(),
        };
        lists.finish();
        (words.index, words.lists) = (index, lists);
        Ok(words)
    }

    /// The phrase that begins with this word.
    pub fn at(&self, list: &Phrases, text: &Text, word: usize) -> Option<Span> {
        list.at(text, text.ids(&self.index), &self.lists, word)
    }

    /// Every phrase in a range of words, also one inside another.
    pub fn all(&self, list: &Phrases, text: &Text, range: std::ops::Range<usize>) -> Vec<Span> {
        range.filter_map(|word| self.at(list, text, word)).collect()
    }

    /// Whether a word stands in any list, so that it may be part of a phrase.
    pub fn knows(&self, word: &str) -> bool {
        let mut text = Text::default();
        text.push(word, 0, &*LEXICON);
        let first = text.word(0).unwrap_or_default();
        let mut found = Vec::new();
        self.index.collect(first, &mut found);
        !found.is_empty()
    }

    pub fn is(&self, list: &Phrases, word: &str) -> bool {
        let mut text = Text::default();
        text.push(word, 0, &*LEXICON);
        self.at(list, &text, 0).is_some()
    }

    /// What texts are about, the first topic that one of them names.
    pub fn topic_among<'t>(&self, texts: impl Iterator<Item = &'t Text>) -> Option<Topic> {
        texts
            .filter_map(|text| {
                let speaks_of = |words: &&TopicWords| {
                    !self
                        .all(&words.about, text, 0..text.tokens().len())
                        .is_empty()
                };
                self.topics.iter().find(speaks_of).map(|words| words.topic)
            })
            .min()
    }
}
