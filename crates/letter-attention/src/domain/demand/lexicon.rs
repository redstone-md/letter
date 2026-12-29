//! The packs that read one mail, asked as if they were one list.

use std::sync::Arc;

use letter_core::SectionKind;

use super::{
    head::{DateOrder, Trust},
    matcher::{Hit, Reading},
    pack::Pack,
    tokens::{FullStops, Span, Text},
    topic::Topic,
    vocabulary::{Entries, Vocabulary, Words},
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

    pub fn read(&self, text: &Text) -> Vec<Reading> {
        self.packs
            .iter()
            .map(|pack| {
                let mut reading = pack.matcher.read(text);
                if self.packs.len() > 1 {
                    reading.count(text, |word| pack.is_common(word));
                }
                reading
            })
            .collect()
    }

    /// Every place where one of the phrases stands, from left to right.
    pub fn find(&self, topic: Topic, text: &Text) -> Vec<Span> {
        let find = || self.find_accepted(topic, text, |_| true);
        text.found(topic, find).to_vec()
    }

    /// Whether a word stands in this list of a language that its sentence may be
    /// in. "Be" denies in Lithuanian, and "do" makes a price in Portuguese.
    pub fn is_own(&self, text: &Text, at: usize, list: fn(&Words) -> &Entries) -> bool {
        let (Some(word), Some(token)) = (text.word(at), text.tokens().get(at)) else {
            return false;
        };
        let known = |reading: &Reading| reading.known(token.sentence);
        let readings = text.readings(self);
        let most = readings.iter().map(known).max().unwrap_or_default();
        let mut packs = self.packs.iter().zip(readings);
        packs.any(|(pack, reading)| known(reading) >= most && list(&pack.words).has(word))
    }

    /// Whether a word is a "not".
    pub fn denies(&self, text: &Text, at: usize) -> bool {
        text.word(at)
            .is_some_and(|word| self.vocabulary.no.has(word))
            && self.is_own(text, at, |words| &words.no)
    }

    /// As `find`, but a refused place hides neither a shorter phrase at the same
    /// word nor another one that begins inside it.
    pub fn find_accepted(
        &self,
        topic: Topic,
        text: &Text,
        accepts: impl Fn(Span) -> bool,
    ) -> Vec<Span> {
        let mut spans = Vec::new();
        self.each(topic, text, accepts, |span| {
            spans.push(span);
            true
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
        self.each(
            topic,
            text,
            |_| true,
            |_| {
                is_found = true;
                false
            },
        );
        is_found
    }

    /// A pack that may only raise mail takes nothing back in a mail that
    /// another one judges.
    fn may_ask(&self, pack: &Pack, topic: Topic) -> bool {
        let lowers = topic.calms() || self.is_sure && topic.lowers();
        pack.head.trust == Trust::Full || !lowers
    }

    /// Whether a sentence may be in the language of a pack. "Kod" is a code in
    /// Czech and "at" in Croatian, so a request or a word that takes something
    /// back counts only where no other language knows more of the sentence. For
    /// other words a little is enough, and English terms stand everywhere.
    fn is_own_sentence(pack: &Pack, topic: Topic, known: usize, most: usize) -> bool {
        let is_partial = pack.head.trust == Trust::Partial;
        // "Send it today": Maltese has "it" before a day on which something ends.
        let moves_dates = matches!(topic, Topic::Ends | Topic::CalledOff);
        if topic.lowers() || moves_dates || topic == Topic::Request && is_partial {
            known >= most
        } else if topic == Topic::Request {
            // Full packs have been measured with the requests they find.
            known * 3 >= most * 2
        } else {
            pack.language == Language::English || known * 4 >= most
        }
    }

    /// Shows `visit` the accepted phrase at every word where one begins, until
    /// it wants no more. Of several, also from different packs, the longest one
    /// counts.
    fn each(
        &self,
        topic: Topic,
        text: &Text,
        accepts: impl Fn(Span) -> bool,
        mut visit: impl FnMut(Span) -> bool,
    ) {
        // "As you asked, we closed it", but not "as you asked, we looked at it,
        // and it will be closed".
        let is_near = |span: Span| {
            let comma = |at: &usize| text.word(*at) == Some(",");
            topic != Topic::AsAsked || (span.first..=span.last).filter(comma).count() < 2
        };
        let most = |sentence: usize| {
            let known = text.readings(self).iter();
            known.map(|reading| reading.known(sentence)).max()
        };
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
            let sentence = text.tokens()[first].sentence;
            let most = most(sentence).unwrap_or_default();
            let mut best: Option<Hit> = None;
            for (pack, reading, places) in &mut packs {
                let own = places.partition_point(|(token, _)| *token == at);
                let (here, later) = places.split_at(own);
                *places = later;
                if here.is_empty()
                    || !Self::is_own_sentence(pack, topic, reading.known(sentence), most)
                {
                    continue;
                }
                let phrases = here.iter().map(|(_, phrase)| *phrase);
                let accepts = |span| is_near(span) && accepts(span);
                let hit =
                    pack.matcher
                        .at((topic, first), text, reading, phrases, accepts, &mut open);
                if let Some(hit) = hit
                    && best.is_none_or(|best| (hit.end, hit.length) > (best.end, best.length))
                {
                    best = Some(hit);
                }
            }
            let Some(hit) = best else {
                continue;
            };
            let last = hit.end - 1;
            if !visit(Span { first, last }) {
                return;
            }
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

impl FullStops for Lexicon {
    fn is_abbreviation(&self, word: &str) -> bool {
        self.vocabulary.abbreviations.has(word)
    }

    fn is_capital_month(&self, word: &str) -> bool {
        let mut months = self.vocabulary.months.iter();
        self.packs.iter().any(|pack| pack.head.capital_nouns)
            && months.any(|month| month.has_whole(word))
    }
}
