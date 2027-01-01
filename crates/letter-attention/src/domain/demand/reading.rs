//! All readers together: from the evidence to `TextFacts`.

use std::{collections::HashSet, sync::Arc};

use letter_core::{MessageContent, SectionKind};

mod machine;

use self::machine::{is_by_machine, machine};
use super::{
    case_number::case_numbers,
    endings::ending,
    findings::{Found, answers_in_quote, limit, short_note},
    forge::without_code,
    hits::Hits,
    imprint::without_imprint,
    lexicon::Lexicon,
    objects::ObjectIndex,
    packs::Packs,
    reports,
    rest::Rest,
    tidying::tidied,
    tokens::Span,
    topic::Topic,
    withdrawn::{ordered, withdraw},
    zones::{Zone, leaves_a_middle},
};
use crate::{
    domain::{
        amount::names_amount,
        dates::{Clock, Times},
        figures,
        language::{Heard, Listener},
        mask,
        place::{code, kind, reader},
        question::questions,
        structure,
    },
    model::{
        deadline::{AnswerWay, Deadline},
        evidence::Evidence,
        facts::TextFacts,
        finding::{AutomaticAnswer, Finding, Loss, What},
        language::Language,
        parties::{ObjectKind, OwnObject},
    },
    ports::rules::LanguageRules,
};

/// Enough to explain a place; a hostile mail could hold thousands.
const MOST_FINDINGS: usize = 400;

/// The word rules of all languages, and what the form of a mail says.
pub struct WordRules {
    packs: Arc<Packs>,
    listener: Listener,
}

impl WordRules {
    /// Prepares the recognition of languages and the English words, which read
    /// every mail. The words of another language are prepared by the first
    /// mail that needs them.
    pub fn new() -> Self {
        Self::with_packs(Packs::shared())
    }

    /// Reads mail with other packs than those of the program.
    pub fn with_packs(packs: Arc<Packs>) -> Self {
        code::prepare();
        kind::prepare();
        reader::prepare();
        figures::prepare();
        reports::prepare();
        mask::prepare();
        structure::prepare();
        let listener = Listener::new(&packs);
        packs.get(Language::English);
        Self { packs, listener }
    }

    /// Which languages a mail is read in, and why.
    pub fn hear(&self, content: &MessageContent) -> Heard {
        self.listener.hear(content)
    }

    /// Whether the new text is so long that its middle is not examined. Such
    /// mail is never quiet or ordinary (specification 5.3, R10).
    pub fn leaves_a_middle(content: &MessageContent) -> bool {
        leaves_a_middle(content)
    }
}

impl Default for WordRules {
    fn default() -> Self {
        Self::new()
    }
}

impl LanguageRules for WordRules {
    fn read(&self, evidence: &Evidence, objects: &[OwnObject]) -> TextFacts {
        let content = &evidence.content;
        let heard = self.listener.hear(content);
        let lexicon = &Lexicon::new(&self.packs, &heard);
        let zones = Zone::all(content, lexicon);
        let reading = Reading {
            lexicon,
            objects: ObjectIndex::new(objects),
            clock: Clock::new(evidence),
            by_machine: is_by_machine(content),
            names_money: names_amount(content),
            is_over: structure::is_marked_over(&content.subject)
                || reports::needs_nothing(lexicon, &zones),
        };
        let mut findings: Vec<Finding> = zones.iter().flat_map(|zone| reading.zone(zone)).collect();
        ordered(lexicon, &zones, &mut findings);
        tidied(lexicon, &zones, &mut findings);
        without_imprint(content, &mut findings);
        findings.extend(reports::faults(lexicon, &zones, reading.is_over));
        without_code(content, &mut findings);
        findings.extend(short_note(content, &findings));
        findings.extend(answers_in_quote(content));
        let ends = |found: &Finding| found.counts && is_ending(&found.what);
        if !findings.iter().any(ends) {
            findings.retain(|found| found.what != What::SaysMore);
        }
        findings.sort_by_key(|found| (found.source.part as u8, found.source.start));
        findings.dedup();
        limit(&mut findings, MOST_FINDINGS);
        let machine = machine(lexicon, content, &zones);
        let automatic = machine.answer(&findings);
        if automatic == Some(AutomaticAnswer::Absence) && machine.is_certain() {
            // "I am away until 5 January, please write to my colleague."
            findings.retain(|found| !asks(&found.what));
        }
        TextFacts {
            language: heard.language,
            nearly: heard.nearly,
            is_foreign: heard.is_foreign,
            findings,
            automatic,
        }
    }
}

fn is_ending(what: &What) -> bool {
    *what == What::Ended { is_fact: true }
}

fn asks(what: &What) -> bool {
    matches!(what, What::Request | What::Demand | What::Deadline(_))
}

struct Reading<'a> {
    lexicon: &'a Lexicon,
    objects: ObjectIndex<'a>,
    clock: Clock,
    by_machine: bool,
    names_money: bool,
    /// The subject says that the reported fault is over, or the text that the
    /// reader has nothing to do about it.
    is_over: bool,
}

impl Reading<'_> {
    fn zone(&self, zone: &Zone<'_>) -> Vec<Finding> {
        let text = &zone.text;
        let mut objects = self.objects.find(&zone.pieces);
        let mine: Vec<Span> = objects
            .iter()
            .filter(|(object, _)| object.kind != ObjectKind::Domain)
            .filter_map(|(_, bytes)| text.span_of(bytes))
            .collect();
        let mut hits = Hits::find(self.lexicon, text, &mine, self.names_money);
        let endings: Vec<_> = self
            .lexicon
            .find(Topic::Ended, text)
            .into_iter()
            .filter_map(|words| ending(&hits, words))
            .collect();
        hits.losses
            .extend(endings.iter().filter_map(|ending| ending.as_loss()));
        let withdrawn = withdraw(&mut hits, zone, self.by_machine, self.is_over);
        let times = Times::read(&hits, &self.clock);
        let (far, deadlines): (Vec<_>, Vec<_>) = times
            .deadlines(&hits, &self.clock)
            .into_iter()
            .partition(|deadline| deadline.ends_far_from(&self.clock));
        hits.losses.retain(|(loss, words)| {
            let is_same = |end: Span| text.sentence_of(end) == text.sentence_of(*words);
            *loss != Loss::Expires || !far.iter().any(|end| is_same(end.words))
        });
        let mut found = Found::new(zone);
        // Nobody knows what else stands in it, so the mail stays in sight.
        let worn_out = text.is_worn_out().then_some(Span { first: 0, last: 0 });
        for words in withdrawn.into_iter().chain(worn_out) {
            found.add(What::Withdrawn, words);
        }
        for (loss, words) in &hits.losses {
            found.add(What::Loss(*loss), *words);
        }
        for ending in &endings {
            let is_fact = ending.is_fact;
            found.add(What::Ended { is_fact }, ending.words);
        }
        for words in &hits.demands {
            found.add(What::Demand, *words);
        }
        for deadline in deadlines {
            let what = What::Deadline(Deadline {
                at: deadline.at,
                other_reading: deadline.other_reading,
                basis: deadline.basis,
                is_uncertain: deadline.is_uncertain,
                quote: found.quote(deadline.words),
            });
            found.add(what, deadline.words);
        }
        for (number, bytes) in case_numbers(self.lexicon, text, &zone.pieces, zone.is_subject()) {
            found.add_bytes(What::CaseNumber(number), bytes);
        }
        // Each object once, at its first place.
        let mut known = HashSet::new();
        objects.retain(|(object, _)| known.insert(*object));
        for (object, bytes) in objects {
            found.add_bytes(What::Names(object.clone()), bytes);
        }
        if matches!(zone.kind, SectionKind::Newest | SectionKind::Forwarded) {
            self.new_text(zone, &hits, &times, &mut found);
        }
        if zone.is_new_text() {
            let facts = endings.iter().filter(|ending| ending.is_fact);
            let facts: Vec<Span> = facts.map(|ending| ending.words).collect();
            let asked = questions(self.lexicon, text, self.by_machine);
            let more = Rest::of(self.lexicon, text).beside(&hits, &facts, &asked);
            if let Some(words) = more {
                found.add(What::SaysMore, words);
            }
        }
        found.findings
    }

    /// What only says something in the words of the sender.
    fn new_text(&self, zone: &Zone<'_>, hits: &Hits<'_>, times: &Times, found: &mut Found<'_>) {
        let text = &zone.text;
        // "Re: Lunch on Friday?" repeats an old question.
        if !(zone.is_subject() && self.lexicon.is_reply(text)) {
            for words in questions(self.lexicon, text, self.by_machine) {
                found.add(What::Question, words);
            }
            for words in &hits.requests {
                found.add(What::Request, *words);
            }
        }
        let ways = [
            (Topic::AnswerPanel, AnswerWay::Panel),
            (Topic::AnswerMail, AnswerWay::Mail),
        ];
        for (topic, way) in ways {
            for words in self.lexicon.find(topic, text) {
                if !hits.follows_a_no(words) {
                    found.add(What::AnswerWay(way), words);
                }
            }
        }
        for words in self.lexicon.find(Topic::SeeFile, text) {
            found.add(What::SeeFile, words);
        }
        for words in self.lexicon.find(Topic::InQuote, text) {
            found.add(What::SeeQuote, words);
        }
        let days = times.days_ahead(hits, &self.clock);
        for words in days
            .into_iter()
            .chain(self.lexicon.find(Topic::AsAsked, text))
            .chain(self.lexicon.find(Topic::Exposed, text))
            .chain(hits.settled.iter().copied())
        {
            found.add(What::Notable, words);
        }
        for words in self.lexicon.find(Topic::PointsElsewhere, text) {
            found.add(What::PointsElsewhere, words);
        }
        for words in self.lexicon.find(Topic::Mine, text) {
            let sentence = text.sentence_of(words);
            let is_near = hits
                .losses
                .iter()
                .any(|(_, loss)| text.sentence_of(*loss) == sentence);
            if is_near {
                found.add(What::ExistingService, words);
            }
        }
    }
}
