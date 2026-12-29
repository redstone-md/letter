//! The lists of `words/states.toml`, ready for searching.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::{
    domain::demand::{Compiler, Matcher, Sets, Span, Text, WordIndex},
    model::incident::Topic,
};

static WORDS: LazyLock<StateWords> = LazyLock::new(|| {
    StateWords::build(include_str!("../../../words/states.toml"))
        .expect("the word lists are part of the program")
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
    pub trouble: Matcher,
    pub normal: Matcher,
    about: Matcher,
}

/// What each list is for stands in the file.
pub struct StateWords {
    index: WordIndex,
    pub topics: [TopicWords; 3],
    pub common_normal: Matcher,
    pub label_attack: Matcher,
    pub label_outage: Matcher,
    pub label_trouble: Matcher,
    pub label_normal: Matcher,
    pub label_normal_apart: Matcher,
    pub condition: Matcher,
    pub earlier: Matcher,
    pub denial: Matcher,
    pub absence: Matcher,
    pub no_end: Matcher,
    pub relapse: Matcher,
    pub nearly: Matcher,
    pub turn: Matcher,
    pub aside: Matcher,
    pub source: Matcher,
    pub target: Matcher,
    pub part: Matcher,
    pub filler: Matcher,
}

impl StateWords {
    pub fn shared() -> &'static Self {
        &WORDS
    }

    fn build(file: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file: File = toml::from_str(file)?;
        let mut index = WordIndex::default();
        let mut compiler = Compiler {
            sets: &file.sets,
            index: &mut index,
            stays_in_clause: false,
        };
        let mut list = |patterns: &[String]| {
            let compiled = patterns.iter().map(|pattern| compiler.compile(pattern));
            compiled.collect::<Result<_, _>>().map(Matcher::new)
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
        Ok(Self {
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
            index,
        })
    }

    /// The phrase that begins with this word.
    pub fn at(&self, list: &Matcher, text: &Text, word: usize) -> Option<Span> {
        list.at(text, text.ids(&self.index), word)
    }

    /// Every phrase in a range of words, also one inside another.
    pub fn all(&self, list: &Matcher, text: &Text, range: std::ops::Range<usize>) -> Vec<Span> {
        range.filter_map(|word| self.at(list, text, word)).collect()
    }

    /// Whether a word stands in any list, so that it may be part of a phrase.
    pub fn knows(&self, word: &str) -> bool {
        let mut text = Text::default();
        text.push(word, 0);
        let first = text.word(0).unwrap_or_default();
        self.index.ids(first).next().is_some()
    }

    pub fn is(&self, list: &Matcher, word: &str) -> bool {
        let mut text = Text::default();
        text.push(word, 0);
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
