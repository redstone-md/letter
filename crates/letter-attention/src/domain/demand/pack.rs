//! The words of one language, ready for searching.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use serde::Deserialize;
use thiserror::Error;

use super::{
    fold::plain,
    head::Head,
    index::WordIndex,
    matcher::Matcher,
    pattern::{Compiler, PatternError, Reach, Sets, WordLists},
    spelling::{Initials, Spelling},
    topic::Topic,
    vocabulary::{TokenList, Words, Writing},
};
use crate::model::language::Language;

/// `words.toml` as it is written.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PackFile {
    pub sets: Sets,
    pub endings: Sets,
    pub spelling: Spelling,
    pub initials: Initials,
    pub words: BTreeMap<Topic, Vec<String>>,
    pub tokens: TokenList,
}

#[derive(Debug, Error)]
pub enum PackError {
    #[error("{0}")]
    Toml(#[from] toml::de::Error),
    #[error("[words] {topic:?}, {pattern:?}: {reason}")]
    Pattern {
        topic: Topic,
        pattern: String,
        reason: PatternError,
    },
}

#[derive(Debug)]
pub struct Pack {
    pub language: Language,
    pub head: Arc<Head>,
    pub matcher: Matcher,
    pub words: Words,
    /// The frequent words of the language in their plain form.
    common: HashSet<Box<str>>,
    /// Every phrase could be read.
    pub is_whole: bool,
}

impl Pack {
    /// Compiles what can be compiled; the mistakes are left out and returned.
    pub fn new(language: Language, head: Arc<Head>, file: &PackFile) -> (Self, Vec<PackError>) {
        let mut index = WordIndex::default();
        let mut lists = WordLists::default();
        let mut mistakes = Vec::new();
        let mut found = Vec::new();
        let mut compiler = Compiler {
            sets: &file.sets,
            endings: &file.endings,
            spelling: &file.spelling,
            initials: &file.initials,
            index: &mut index,
            lists: &mut lists,
            ready: HashMap::new(),
            known: HashMap::new(),
        };
        let no = compiler.words(&file.tokens.no);
        for (topic, patterns) in &file.words {
            let reach = match topic {
                Topic::NotNeeded | Topic::Offer => Reach::ClauseUpTo(&no),
                Topic::AsAsked => Reach::SentenceUpTo(&no),
                topic if topic.takes_back() => Reach::Clause,
                _ => Reach::Sentence,
            };
            let mut programs = Vec::with_capacity(patterns.len());
            for pattern in patterns {
                match compiler.compile(pattern, reach) {
                    Ok(program) => programs.push(program),
                    Err(reason) => mistakes.push(PackError::Pattern {
                        topic: *topic,
                        pattern: pattern.clone(),
                        reason,
                    }),
                }
            }
            found.push((*topic, programs));
        }
        lists.finish();
        let writing = Writing {
            endings: &file.endings,
            spelling: &file.spelling,
            initials: &file.initials,
        };
        let common = head.common.iter().map(|word| plain(word).into()).collect();
        let pack = Self {
            language,
            head,
            common,
            matcher: Matcher::new(index, lists, found),
            words: Words::new(&file.tokens, &writing),
            is_whole: mistakes.is_empty(),
        };
        (pack, mistakes)
    }

    /// Whether a word, given in its plain form, is a frequent one.
    pub fn is_common(&self, plain: &str) -> bool {
        self.common.contains(plain)
    }

    pub fn read(text: &str) -> Result<PackFile, PackError> {
        Ok(toml::from_str(text)?)
    }
}
