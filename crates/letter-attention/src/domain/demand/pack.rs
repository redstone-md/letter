//! The words of one language, ready for searching.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use serde::Deserialize;
use thiserror::Error;

use super::{
    head::Head,
    index::WordIndex,
    matcher::Matcher,
    pattern::{Compiler, PatternError, Sets, WordLists},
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
            stays_in_clause: false,
            ready: HashMap::new(),
        };
        for (topic, patterns) in &file.words {
            compiler.stays_in_clause = topic.takes_back();
            let mut programs = Vec::with_capacity(patterns.len());
            for pattern in patterns {
                match compiler.compile(pattern) {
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
        let pack = Self {
            language,
            head,
            matcher: Matcher::new(index, lists, found),
            words: Words::new(&file.tokens, &writing),
            is_whole: mistakes.is_empty(),
        };
        (pack, mistakes)
    }

    pub fn read(text: &str) -> Result<PackFile, PackError> {
        Ok(toml::from_str(text)?)
    }
}
