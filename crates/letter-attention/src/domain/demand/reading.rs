//! All readers together: from the evidence to `TextFacts`.

use letter_core::{MessageContent, SectionKind};

use super::{
    case_number::case_numbers,
    endings::ending,
    findings::{Found, short_note},
    hits::Hits,
    lexicon::{Lexicon, Topic},
    objects::ObjectIndex,
    tokens::Text,
    zones::{Zone, leaves_a_middle},
};
use crate::{
    domain::{
        automatic::automatic_answer, dates, dates::Clock, language::language_of,
        question::questions,
    },
    model::{
        deadline::{AnswerWay, Deadline},
        evidence::Evidence,
        facts::TextFacts,
        finding::{AutomaticAnswer, Finding, Language, What},
        parties::OwnObject,
    },
    ports::rules::LanguageRules,
};

/// Enough to explain a place; a hostile mail could hold thousands.
const MOST_FINDINGS: usize = 400;

/// The word rules for ru, uk, cs and en.
pub struct WordRules {
    lexicon: &'static Lexicon,
}

impl WordRules {
    /// Prepares the word lists. The first call takes a moment, so make it
    /// before mail is waiting.
    pub fn new() -> Self {
        Self {
            lexicon: Lexicon::shared(),
        }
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
        let language = language_of(content);
        let zones = Zone::all(content);
        let reading = Reading {
            lexicon: self.lexicon,
            objects: ObjectIndex::new(objects),
            clock: Clock::new(evidence),
            // Only English mail writes the month first.
            month_may_lead: matches!(language, None | Some(Language::English)),
            by_machine: is_by_machine(content),
        };
        let mut findings: Vec<Finding> = zones.iter().flat_map(|zone| reading.zone(zone)).collect();
        findings.extend(short_note(content, &findings));
        findings.sort_by_key(|found| (found.source.part as u8, found.source.start));
        findings.dedup();
        findings.truncate(MOST_FINDINGS);
        let automatic = self.automatic(content, &zones, &findings);
        if automatic == Some(AutomaticAnswer::Absence) {
            // "I am away until 5 January, please write to my colleague."
            findings.retain(|found| !asks(&found.what));
        }
        TextFacts {
            language,
            findings,
            automatic,
        }
    }
}

impl WordRules {
    fn automatic(
        &self,
        content: &MessageContent,
        zones: &[Zone<'_>],
        findings: &[Finding],
    ) -> Option<AutomaticAnswer> {
        let subject = zones.iter().find(|zone| zone.is_subject())?;
        let body: Vec<&Text> = zones
            .iter()
            .filter(|zone| zone.is_new_text())
            .map(|zone| &zone.text)
            .collect();
        let has_loss = findings
            .iter()
            .any(|found| found.counts && matches!(found.what, What::Loss(_)));
        automatic_answer(content, self.lexicon, &subject.text, &body, has_loss)
    }
}

fn asks(what: &What) -> bool {
    matches!(what, What::Request | What::Demand | What::Deadline(_))
}

struct Reading<'a> {
    lexicon: &'a Lexicon,
    objects: ObjectIndex<'a>,
    clock: Clock,
    month_may_lead: bool,
    by_machine: bool,
}

impl Reading<'_> {
    fn zone(&self, zone: &Zone<'_>) -> Vec<Finding> {
        let text = &zone.text;
        let mut hits = Hits::find(self.lexicon, text);
        let endings: Vec<_> = self
            .lexicon
            .find(Topic::Ended, text)
            .into_iter()
            .filter_map(|words| ending(&hits, words))
            .collect();
        hits.losses
            .extend(endings.iter().filter_map(|ending| ending.as_loss()));
        let mut found = Found::new(zone);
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
        for deadline in dates::deadlines(&hits, &self.clock, self.month_may_lead) {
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
        for (object, bytes) in self.objects.find(&zone.pieces) {
            found.add_bytes(What::Names(object.clone()), bytes);
        }
        if matches!(zone.kind, SectionKind::Newest | SectionKind::Forwarded) {
            self.new_text(zone, &hits, &mut found);
        }
        found.findings
    }

    /// What only says something in the words of the sender.
    fn new_text(&self, zone: &Zone<'_>, hits: &Hits<'_>, found: &mut Found<'_>) {
        let text = &zone.text;
        // "Re: Lunch on Friday?" repeats an old question.
        let is_old = zone.is_subject()
            && self
                .lexicon
                .find(Topic::ReplyPrefix, text)
                .iter()
                .any(|words| words.first == 0 && text.word(words.last + 1) == Some(":"));
        if !is_old {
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
        for words in self.lexicon.find(Topic::PointsElsewhere, text) {
            found.add(What::PointsElsewhere, words);
        }
        for words in self.lexicon.find(Topic::Mine, text) {
            let sentence = text.sentence_of(words);
            let is_near = hits
                .losses
                .iter()
                .any(|(_, loss)| text.sentence_of(*loss).abs_diff(sentence) <= 1);
            if is_near {
                found.add(What::ExistingService, words);
            }
        }
    }
}

/// Nobody typed this mail for one reader.
fn is_by_machine(content: &MessageContent) -> bool {
    let sender = content.sender().email.to_lowercase();
    let name = sender.split('@').next().unwrap_or_default();
    let is_robot = [
        "noreply",
        "no-reply",
        "donotreply",
        "do-not-reply",
        "notification",
        "newsletter",
    ]
    .iter()
    .any(|robot| name.contains(robot));
    is_robot
        || content.is_bulk()
        || content
            .auto_submitted
            .as_deref()
            .is_some_and(|value| value != "no")
}
