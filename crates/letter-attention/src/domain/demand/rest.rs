//! What a text says besides greetings, thanks and set phrases.

use super::{
    hits::Hits,
    lexicon::Lexicon,
    tokens::{Span, Text},
    topic::Topic,
};

/// Phrases that say nothing beside the one thing a mail is about.
const HARMLESS: [Topic; 7] = [
    Topic::Courtesy,
    Topic::NotNeeded,
    Topic::Offer,
    Topic::Disclaimer,
    Topic::Receipt,
    Topic::CaseLabel,
    Topic::AutomaticNote,
];
/// So many words may be left over beside an ending: a product, a name.
const FEW: usize = 2;
/// A greeting names nobody longer than this.
const LONGEST_NAME: usize = 3;
/// Name, post, company and town after "kind regards".
const LONGEST_SIGNATURE: usize = 14;

/// Which words of a text no harmless phrase explains.
pub struct Rest<'a> {
    lexicon: &'a Lexicon,
    text: &'a Text,
    is_covered: Vec<bool>,
}

impl<'a> Rest<'a> {
    pub fn of(lexicon: &'a Lexicon, text: &'a Text) -> Self {
        let mut rest = Self {
            lexicon,
            text,
            is_covered: vec![false; text.tokens().len()],
        };
        for topic in HARMLESS {
            for span in lexicon.find(topic, text) {
                // "The problem is not solved" is no courtesy.
                if topic != Topic::Courtesy || !rest.has_no(span) {
                    rest.cover(span);
                }
            }
        }
        for greeting in lexicon.find(Topic::Greeting, text) {
            rest.cover_name(greeting);
        }
        if let Some(farewell) = lexicon.find(Topic::Farewell, text).last() {
            let left = text.tokens().len() - farewell.first;
            if left <= LONGEST_SIGNATURE {
                rest.is_covered[farewell.first..].fill(true);
            } else {
                rest.cover(*farewell);
            }
        }
        rest
    }

    /// Phrases of these topics say nothing new either.
    pub fn without(mut self, topics: &[Topic]) -> Self {
        for topic in topics {
            for span in self.lexicon.find(*topic, self.text) {
                self.cover(span);
            }
        }
        self
    }

    /// The first words that say more than "it is closed", if any do. The words
    /// between the ends of `endings` count: "ticket 417 about web-1 is closed".
    pub fn beside(mut self, hits: &Hits<'_>, endings: &[Span], asked: &[Span]) -> Option<Span> {
        for ending in endings {
            self.is_covered[ending.first] = true;
            self.is_covered[ending.last] = true;
        }
        let asks = hits.requests.iter().chain(&hits.demands).chain(asked);
        let open: Vec<usize> = self.words().collect();
        let is_open = |span: &&Span| open.iter().any(|at| span.first <= *at && *at <= span.last);
        if let Some(asks) = asks.into_iter().find(is_open) {
            return Some(*asks);
        }
        let words = &self.lexicon.vocabulary;
        let things = self.lexicon.find(Topic::Service, self.text);
        let is_heavy = |at: &&usize| {
            let word = self.text.word(**at).unwrap_or_default();
            words.no.has(word)
                || words.cause.has(word)
                || things
                    .iter()
                    .any(|thing| thing.first <= **at && **at <= thing.last)
        };
        let first = open.iter().find(is_heavy);
        let first = first.or_else(|| open.iter().filter(|at| self.is_content(**at)).nth(FEW))?;
        Some(Span {
            first: *first,
            last: *first,
        })
    }

    /// Words of sentences in which no harmless phrase stands at all.
    pub fn in_other_sentences(&self) -> usize {
        (0..self.text.sentences())
            .map(|index| self.text.sentence(index))
            .filter(|sentence| !self.is_covered[sentence.clone()].contains(&true))
            .map(|sentence| sentence.filter(|at| self.is_content(*at)).count())
            .sum()
    }

    fn words(&self) -> impl Iterator<Item = usize> {
        (0..self.is_covered.len()).filter(|at| {
            let word = self.text.word(*at).unwrap_or_default();
            let words = &self.lexicon.vocabulary;
            !self.is_covered[*at]
                && word.contains(char::is_alphabetic)
                && (words.no.has(word) || words.cause.has(word) || self.is_content(*at))
        })
    }

    fn is_content(&self, at: usize) -> bool {
        let words = &self.lexicon.vocabulary;
        self.text.word(at).is_some_and(|word| {
            word.contains(char::is_alphabetic)
                && ![&words.helper, &words.small, &words.this, &words.into]
                    .iter()
                    .any(|set| set.has(word))
        })
    }

    fn has_no(&self, span: Span) -> bool {
        (span.first..=span.last)
            .filter_map(|at| self.text.word(at))
            .any(|word| self.lexicon.vocabulary.no.has(word))
    }

    fn cover(&mut self, span: Span) {
        self.is_covered[span.first..=span.last].fill(true);
    }

    /// "Dear Mr Novak," with the name, but not what follows the comma.
    fn cover_name(&mut self, greeting: Span) {
        let end = self.text.sentence(self.text.sentence_of(greeting)).end;
        let after = greeting.last + 1;
        let comma = (after..end).find(|at| self.text.word(*at) == Some(","));
        let name = comma.unwrap_or(end);
        let last = if name - after <= LONGEST_NAME {
            name.max(after) - 1
        } else {
            greeting.last
        };
        self.cover(Span {
            first: greeting.first,
            last,
        });
    }
}
