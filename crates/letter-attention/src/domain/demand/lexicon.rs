//! The word lists of the four languages and a short one of their neighbours,
//! ready for searching.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;

use super::{
    index::WordIndex,
    matcher::Matcher,
    pattern::{Compiler, Sets, Step},
    tokens::{Span, Text},
    vocabulary::{TokenList, Vocabulary},
};
use crate::model::finding::Language;

/// Every list is searched in all languages at once: mail is often mixed, and
/// recognising the language of a short text is less sure than its words.
static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    Lexicon::build(&[
        include_str!("../../../words/en.toml"),
        include_str!("../../../words/ru.toml"),
        include_str!("../../../words/uk.toml"),
        include_str!("../../../words/cs.toml"),
        include_str!("../../../words/neighbours.toml"),
    ])
});

/// The lists under `[words]`; what each one is for stands in the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Suspended,
    Closed,
    Expires,
    Abuse,
    Legal,
    Overdue,
    PaymentFailed,
    Demand,
    Request,
    Now,
    Core,
    Service,
    Mine,
    Other,
    NotNeeded,
    Offer,
    MissingGoods,
    ServiceQuestion,
    Disclaimer,
    Advice,
    Promise,
    Delivery,
    Sale,
    AnswerMail,
    AnswerPanel,
    SeeFile,
    PointsElsewhere,
    Ended,
    Greeting,
    Farewell,
    Courtesy,
    Locked,
    InQuote,
    AsAsked,
    Exposed,
    RenewsItself,
    NoAction,
    Condition,
    Receipt,
    ReceiptPromise,
    AutomaticReply,
    AutomaticNote,
    Absence,
    CaseLabel,
    ReplyPrefix,
    Within,
    Left,
    By,
    Ends,
    CalledOff,
    Today,
    Tomorrow,
    AfterTomorrow,
    DayEnd,
    WeekEnd,
    MonthEnd,
    YearEnd,
}

impl Topic {
    /// Whether a hit makes other hits worthless.
    fn takes_back(self) -> bool {
        matches!(
            self,
            Self::NotNeeded | Self::Disclaimer | Self::Advice | Self::Offer | Self::Courtesy
        )
    }
}

/// One file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WordList {
    sets: Sets,
    words: BTreeMap<Topic, Vec<String>>,
    tokens: TokenList,
}

/// All lists together.
pub struct Lexicon {
    index: WordIndex,
    topics: BTreeMap<Topic, Matcher>,
    pub vocabulary: Vocabulary,
    /// For Russian text, in which "1 год" is a year and no Ukrainian hour.
    russian: Vocabulary,
}

impl Lexicon {
    /// The lists that come with the program.
    pub fn shared() -> &'static Self {
        &LEXICON
    }

    fn build(files: &[&str]) -> Self {
        let mut index = WordIndex::default();
        let mut phrases: BTreeMap<Topic, Vec<Vec<Step>>> = BTreeMap::new();
        let mut vocabulary = Vocabulary::default();
        for file in files {
            let list: WordList =
                toml::from_str(file).expect("the word lists are part of the program");
            let mut compiler = Compiler {
                sets: &list.sets,
                index: &mut index,
                stays_in_clause: false,
            };
            for (topic, patterns) in &list.words {
                compiler.stays_in_clause = topic.takes_back();
                let compiled = patterns.iter().map(|pattern| {
                    compiler
                        .compile(pattern)
                        .expect("the word lists are part of the program")
                });
                phrases.entry(*topic).or_default().extend(compiled);
            }
            vocabulary.add(&list.tokens);
        }
        let topics = phrases
            .into_iter()
            .map(|(topic, phrases)| (topic, Matcher::new(phrases)));
        Self {
            topics: topics.collect(),
            index,
            russian: vocabulary.clone().with_years_before_hours(),
            vocabulary,
        }
    }

    /// The words about time as the language of the mail means them.
    pub fn vocabulary_in(&self, language: Option<Language>) -> &Vocabulary {
        match language {
            Some(Language::Russian) => &self.russian,
            _ => &self.vocabulary,
        }
    }

    /// Every place where one of the phrases stands, from left to right.
    pub fn find(&self, topic: Topic, text: &Text) -> Vec<Span> {
        self.find_accepted(topic, text, |_| true)
    }

    /// As `find`, but a refused place does not hide another one that begins
    /// inside it.
    pub fn find_accepted(
        &self,
        topic: Topic,
        text: &Text,
        accepts: impl Fn(Span) -> bool,
    ) -> Vec<Span> {
        let mut spans = Vec::new();
        let Some(matcher) = self.topics.get(&topic) else {
            return spans;
        };
        let ids = text.ids(&self.index);
        let mut at = 0;
        while at < text.tokens().len() {
            let found = matcher.at(text, ids, at).filter(|span| accepts(*span));
            at = found.map_or(at, |span| span.last) + 1;
            spans.extend(found);
        }
        spans
    }

    /// Whether a subject begins with "Re:".
    pub fn is_reply(&self, subject: &Text) -> bool {
        self.find(Topic::ReplyPrefix, subject)
            .iter()
            .any(|words| words.first == 0 && subject.word(words.last + 1) == Some(":"))
    }

    /// Whether one of the phrases stands anywhere.
    pub fn has(&self, topic: Topic, text: &Text) -> bool {
        let Some(matcher) = self.topics.get(&topic) else {
            return false;
        };
        let ids = text.ids(&self.index);
        (0..text.tokens().len()).any(|at| matcher.at(text, ids, at).is_some())
    }
}
