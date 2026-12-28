use std::collections::HashSet;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{Gap, PortError, SourceRange};

use super::{
    decisions::Decisions,
    newsletter::{self, Pattern},
};
use crate::{
    domain::{
        cases::Joined,
        habit::{Habit, Manner},
        mask, phrase,
    },
    model::{
        approval::Approval,
        deadline::{Deadline, DeadlineBasis},
        evidence::Evidence,
        facts::Facts,
        finding::{AutomaticAnswer, Finding, Loss, What},
        parties::{Organisation, OwnObject, Party},
        reason::{Reason, ReasonValue, Rule},
    },
    ports::{history::History, ledger::Ledger},
};

mod sender;

/// Under this many days read back, new texts are folded into one line.
const LONG_HISTORY_DAYS: i64 = 90;
/// "I am one of at most 3 recipients."
const FEW_RECIPIENTS: u32 = 3;
const MAX_QUOTE: usize = 300;
/// A `Date` header that is older than this says nothing about the delay.
const LONGEST_DELAY_DAYS: i64 = 3;

/// Everything the order of decision looks at, asked from the ports once.
pub(crate) struct Context<'a> {
    pub evidence: &'a Evidence,
    pub facts: &'a Facts,
    /// The moment the message is judged from.
    pub at: DateTime<Utc>,
    pub organisation: Option<Organisation>,
    pub decisions: Decisions,
    pub case: Option<Joined>,
    /// The user put mail of this thread away until an answer comes.
    pub is_awaited: bool,
    /// Mails with this text that came before this one.
    pub seen_before: u32,
    /// Nothing came from this sender before.
    pub is_first_mail: bool,
    pub is_history_short: bool,
    /// The newsletter has the look of earlier ones of its sender.
    pub known_pattern: Option<Pattern>,
    /// Whether the sender usually writes like this.
    pub manner: Manner,
}

impl<'a> Context<'a> {
    pub fn gather(
        evidence: &'a Evidence,
        facts: &'a Facts,
        history: &dyn History,
        ledger: &dyn Ledger,
        approvals: &[Approval],
    ) -> Result<Self, PortError> {
        let at = evidence.seen_from();
        let organisation = match &facts.sender.party {
            Party::Organisation(id) => ledger.organisation(id.as_str())?,
            Party::Person(_) => None,
        };
        let mut seen_before = 0;
        for print in facts.prints.iter().filter(|print| print.is_complete) {
            let seen = history.text(&print.key, at)?;
            seen_before = seen_before.max(seen.map_or(0, |text| text.count));
        }
        let read_back = history.read_back_to(evidence.account())?;
        let long_ago = at.checked_sub_signed(TimeDelta::days(LONG_HISTORY_DAYS));
        let is_history_short = match (read_back, long_ago) {
            (Some(read_back), Some(long_ago)) => read_back > long_ago,
            _ => true,
        };
        let habit = Habit::of(evidence, facts, history)?;
        Ok(Self {
            evidence,
            facts,
            at,
            organisation,
            decisions: Decisions::gather(evidence, facts, history, &habit, ledger, approvals)?,
            case: Joined::find(evidence, facts, ledger)?,
            is_awaited: super::decisions::is_awaited(evidence, ledger)?,
            seen_before,
            is_first_mail: history.party(&facts.sender.party, at)?.count == 0,
            is_history_short,
            known_pattern: newsletter::known_pattern(evidence, facts, &habit),
            manner: habit.manner(facts),
        })
    }

    /// What the sender wrote now. The rest is only good for R10.
    pub fn counted(&self) -> impl Iterator<Item = &'a Finding> {
        self.facts
            .text
            .findings
            .iter()
            .filter(|finding| finding.counts)
    }

    /// Stated losses, without the words that say a ticket has been closed. What
    /// may happen stands before its reason: before the unpaid bill in "if it is
    /// not paid, the server will be suspended", and before the accusation that
    /// most subjects begin with.
    pub fn losses(&self) -> impl Iterator<Item = (Loss, &'a Finding)> {
        let mut losses: Vec<_> = self
            .counted()
            .filter_map(|finding| match finding.what {
                What::Loss(loss) if !is_ending(self.facts, loss, finding.source) => {
                    Some((loss, finding))
                }
                _ => None,
            })
            .collect();
        losses.sort_by_key(|(loss, _)| match loss {
            Loss::Overdue | Loss::PaymentFailed => 1,
            Loss::Abuse => 2,
            _ => 0,
        });
        losses.into_iter()
    }

    /// Dates that lay ahead when the mail was written, or that nobody could
    /// read. "Immediately" and "within 24 hours" count however late the mail
    /// arrives: they are counted from the writing, and a passed one matters
    /// most.
    pub fn deadlines(&self) -> impl Iterator<Item = (&'a Deadline, &'a Finding)> {
        let from = self.writing();
        self.counted()
            .filter_map(|finding| match &finding.what {
                What::Deadline(deadline) => Some((deadline, finding)),
                _ => None,
            })
            .filter(move |(deadline, _)| is_ahead(deadline, from))
    }

    /// The earlier of writing and arrival, unless the header is absurd (5.7).
    fn writing(&self) -> Option<DateTime<Utc>> {
        let arrival = self.arrival()?;
        let written = self.evidence.content.written_at.filter(|written| {
            let delay = arrival.signed_duration_since(*written);
            (TimeDelta::zero()..=TimeDelta::days(LONGEST_DELAY_DAYS)).contains(&delay)
        });
        Some(written.unwrap_or(arrival))
    }

    pub fn arrival(&self) -> Option<DateTime<Utc>> {
        self.evidence
            .arrival
            .at
            .or(self.evidence.content.written_at)
    }

    /// The first words that ask the user for something.
    pub fn question(&self) -> Option<&'a Finding> {
        let is_for_me = self.facts.is_addressed_to_me || self.facts.recipients <= FEW_RECIPIENTS;
        self.counted()
            .find(|finding| matches!(finding.what, What::Question | What::Request | What::Demand))
            .filter(|_| is_for_me)
    }

    /// It asks for something, sets a date or names a day.
    pub fn asks(&self) -> bool {
        self.question().is_some()
            || self.deadlines().next().is_some()
            || super::newsletter::notable(self).is_some()
    }

    /// The sender wrote all of this often before, but for names and values, and
    /// what it asks for stands in the part that never changes.
    pub fn repeats_itself(&self) -> bool {
        self.manner == Manner::Usual { asks_anew: false }
    }

    /// Whether it asks for something that neither the user nor repetition has
    /// settled. No list has the words for every demand, but most of them name
    /// a day, so a day counts too, unless it is the usual one of a notice.
    pub fn asks_for_a_look(&self) -> bool {
        let is_usual = matches!(self.manner, Manner::Usual { .. });
        let mut counted = self.counted();
        let demands = counted.any(|found| found.what == What::Demand);
        let asks = self.question().is_some() && (demands || !self.repeats_itself());
        let is_settled = self.decisions.is_usual;
        !is_settled
            && (asks
                || self.deadlines().next().is_some()
                || (!is_usual && super::newsletter::notable(self).is_some()))
    }

    /// A receipt or an absence note. Mail that a system merely marks as
    /// automatic may still be the answer of a person at a help desk. A bounce
    /// is automatic too, and always news.
    pub fn is_mere_receipt(&self) -> bool {
        if self.facts.failure.is_some() {
            return false;
        }
        match self.facts.text.automatic {
            None => false,
            Some(AutomaticAnswer::Receipt | AutomaticAnswer::Absence) => true,
            Some(AutomaticAnswer::Other) => {
                self.question().is_none()
                    && self.losses().next().is_none()
                    && self.deadlines().next().is_none()
                    && !crate::domain::closing::is_said(self.facts)
            }
        }
    }

    /// A receipt in the words of one. The mark of a machine alone proves
    /// nothing about its text.
    pub fn is_worded_receipt(&self) -> bool {
        self.is_mere_receipt() && self.facts.text.automatic != Some(AutomaticAnswer::Other)
    }

    /// The user's own servers, addresses and domains the new text names.
    pub fn own_objects(&self) -> Vec<(OwnObject, SourceRange)> {
        let mut known = HashSet::new();
        self.counted()
            .filter_map(|finding| match &finding.what {
                What::Names(object) => Some((object.clone(), finding.source)),
                _ => None,
            })
            .filter(|(object, _)| known.insert(object.clone()))
            .collect()
    }

    pub fn has_gap(&self) -> bool {
        !self.facts.gaps.is_empty()
    }

    pub fn has_text_gap(&self) -> bool {
        self.facts
            .gaps
            .iter()
            .any(|gap| !matches!(gap, Gap::File(_)))
    }

    /// The words of a finding, as they stand at its place. A range that does
    /// not fit loses the words, not the finding.
    pub fn quote(&self, source: SourceRange) -> String {
        self.words(source, |text| text.get(source.start..source.end))
    }

    fn words(&self, source: SourceRange, cut: impl Fn(&str) -> Option<&str>) -> String {
        let text = self.evidence.content.text_of(source.part);
        let words = text.and_then(cut).unwrap_or(&self.evidence.content.subject);
        let words = mask::one_line(words);
        mask::within(&words, MAX_QUOTE).to_owned()
    }

    /// A reason in the words of the mail, which stands alone and therefore is a
    /// whole phrase.
    pub fn quoted(&self, rule: Rule, source: SourceRange) -> Reason {
        let phrase = self.words(source, |text| {
            phrase::around(text, source.start..source.end)
        });
        Reason {
            rule,
            value: ReasonValue::Quote(phrase),
            source: Some(source),
        }
    }
}

/// Whether a date lay ahead at that moment, in one of its readings.
pub(crate) fn is_ahead(deadline: &Deadline, from: Option<DateTime<Utc>>) -> bool {
    let (Some(due), Some(from)) = (deadline.at, from) else {
        return true;
    };
    matches!(
        deadline.basis,
        DeadlineBasis::AtOnce | DeadlineBasis::Within { .. }
    ) || due >= from
        || deadline.other_reading.is_some_and(|other| other >= from)
}

/// "The ticket has been closed" is news, not a threat.
pub(crate) fn is_ending(facts: &Facts, loss: Loss, source: SourceRange) -> bool {
    loss == Loss::Closed
        && facts.text.findings.iter().any(|finding| {
            finding.what == What::Ended { is_fact: true }
                && finding.source.part == source.part
                && finding.source.start < source.end
                && source.start < finding.source.end
        })
}

/// A reason that does not stand in the mail.
pub(crate) fn fact(rule: Rule, value: ReasonValue) -> Reason {
    Reason {
        rule,
        value,
        source: None,
    }
}
