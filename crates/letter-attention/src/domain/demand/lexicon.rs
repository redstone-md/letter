//! The packs that read one mail, asked as if they were one list.

use std::sync::Arc;

use letter_core::SectionKind;

use super::{
    head::{DateOrder, Trust},
    matcher::{Hit, Reading},
    pack::Pack,
    tokens::{Span, Text},
    topic::Topic,
    vocabulary::Vocabulary,
};
use crate::{domain::language::Heard, model::language::Language};

use super::packs::Packs;

/// Where the phrases of a topic begin and end in one reading of a text.
type Places<'a> = (&'a Pack, &'a Reading, &'a [(u32, u32)]);

/// Mail is often mixed, and recognising the language of a short text is less
/// sure than its words, so several packs may read a mail together.
pub struct Lexicon {
    packs: Vec<Arc<Pack>>,
    pub vocabulary: Vocabulary,
    order: DateOrder,
    orders: Vec<(SectionKind, DateOrder)>,
    /// The mail is in a language whose pack may judge.
    is_sure: bool,
}

impl Lexicon {
    /// The packs for a mail in which these languages were heard.
    pub fn new(packs: &Packs, heard: &Heard) -> Self {
        let mut vocabulary = Vocabulary::default();
        let packs: Vec<Arc<Pack>> = heard
            .packs
            .iter()
            .filter_map(|language| packs.get(*language).cloned())
            .collect();
        let is_sure = heard.language.is_some();
        for pack in &packs {
            // "Nu" denies in Romanian and means "now" in Dutch.
            let may_deny = !is_sure || pack.head.trust == Trust::Full;
            vocabulary.add(&pack.words, may_deny);
            if heard.language == Some(pack.language) {
                vocabulary.prefer_years_of(&pack.words);
            }
        }
        let order = order_of(&packs, &heard.likely);
        let elsewhere = heard.elsewhere.iter();
        let orders = elsewhere
            .map(|(kind, likely)| (*kind, order_of(&packs, likely)))
            .collect();
        Self {
            packs,
            vocabulary,
            order,
            orders,
            is_sure,
        }
    }

    /// How dates are written in one part of the mail.
    pub fn date_order(&self, kind: SectionKind) -> DateOrder {
        let own = self.orders.iter().find(|(other, _)| *other == kind);
        own.map_or(self.order, |(_, order)| *order)
    }

    pub fn languages(&self) -> impl Iterator<Item = Language> {
        self.packs.iter().map(|pack| pack.language)
    }

    /// Whether a language in which "5. Januar" has a capital reads the mail.
    pub fn has_capital_nouns(&self) -> bool {
        self.packs.iter().any(|pack| pack.head.capital_nouns)
    }

    pub fn read(&self, text: &Text) -> Vec<Reading> {
        self.packs
            .iter()
            .map(|pack| pack.matcher.read(text))
            .collect()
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
        self.each(topic, text, |span| {
            let is_accepted = accepts(span);
            if is_accepted {
                spans.push(span);
            }
            Next::After(if is_accepted { span.last } else { span.first })
        });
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
        let mut is_found = false;
        self.each(topic, text, |_| {
            is_found = true;
            Next::Stop
        });
        is_found
    }

    /// A pack that may only raise mail takes nothing back in a mail that
    /// another one judges.
    fn may_ask(&self, pack: &Pack, topic: Topic) -> bool {
        let lowers = topic.calms() || self.is_sure && topic.lowers();
        pack.head.trust == Trust::Full || !lowers
    }

    /// Shows `visit` the phrase at every word where one begins. Of several,
    /// also from different packs, the longest one counts.
    fn each(&self, topic: Topic, text: &Text, mut visit: impl FnMut(Span) -> Next) {
        let mut open = Vec::new();
        let mut packs: Vec<Places<'_>> = self
            .packs
            .iter()
            .zip(text.readings(self))
            .filter(|(pack, _)| self.may_ask(pack, topic))
            .map(|(pack, reading)| (&**pack, reading, reading.places(topic)))
            .filter(|(_, _, places)| !places.is_empty())
            .collect();
        while let Some(at) = packs
            .iter()
            .filter_map(|(_, _, places)| Some(places.first()?.0))
            .min()
        {
            let first = at as usize;
            let mut best: Option<Hit> = None;
            for (pack, reading, places) in &mut packs {
                let own = places.partition_point(|(token, _)| *token == at);
                let (here, later) = places.split_at(own);
                *places = later;
                let phrases = here.iter().map(|(_, phrase)| *phrase);
                let hit = pack
                    .matcher
                    .at(topic, text, reading, first, phrases, &mut open);
                if let Some(hit) = hit
                    && best.is_none_or(|best| hit.length > best.length)
                {
                    best = Some(hit);
                }
            }
            let Some(hit) = best else {
                continue;
            };
            let next = visit(Span {
                first,
                last: hit.end - 1,
            });
            let Next::After(last) = next else {
                return;
            };
            for (_, _, places) in &mut packs {
                let passed = places.partition_point(|(token, _)| *token as usize <= last);
                *places = &places[passed..];
            }
        }
    }
}

/// Whoever is not sure of the language allows for both orders.
fn order_of(packs: &[Arc<Pack>], likely: &[Language]) -> DateOrder {
    let mut orders = likely.iter().map(|language| {
        let pack = packs.iter().find(|pack| pack.language == *language);
        pack.map_or(DateOrder::MonthOrDay, |pack| pack.head.date_order)
    });
    match orders.next() {
        Some(first) if orders.all(|order| order == first) => first,
        _ => DateOrder::MonthOrDay,
    }
}

/// Where the search goes on.
enum Next {
    After(usize),
    Stop,
}
