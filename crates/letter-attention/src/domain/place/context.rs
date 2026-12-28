use std::collections::HashSet;

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{Gap, PortError, SourceRange};

use super::decisions::Decisions;
use crate::{
    domain::cases::Joined,
    model::{
        deadline::{Deadline, DeadlineBasis},
        evidence::{Evidence, FoundIn},
        facts::{Facts, MailKind},
        finding::{AutomaticAnswer, Finding, Loss, What},
        parties::{Organisation, OwnObject, Party},
        reason::{Reason, ReasonValue, Rule},
        sender::{Relation, Standing},
    },
    ports::{history::History, ledger::Ledger},
};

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
}

impl<'a> Context<'a> {
    pub fn gather(
        evidence: &'a Evidence,
        facts: &'a Facts,
        history: &dyn History,
        ledger: &dyn Ledger,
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
        Ok(Self {
            evidence,
            facts,
            at,
            organisation,
            decisions: Decisions::gather(evidence, facts, history, ledger)?,
            case: Joined::find(evidence, facts, ledger)?,
            is_awaited: super::decisions::is_awaited(evidence, ledger)?,
            seen_before,
            is_first_mail: history.party(&facts.sender.party, at)?.count == 0,
            is_history_short,
        })
    }

    pub fn is_proven(&self) -> bool {
        self.facts.sender.standing == Standing::Proven
    }

    pub fn is_contradicted(&self) -> bool {
        self.facts.sender.standing == Standing::Contradicted
    }

    pub fn is_known(&self) -> bool {
        // Marking an organisation as important is a relation (5.6).
        self.facts.sender.relation.is_known() || self.is_important()
    }

    /// Proven and known: only such a sender opens a case by itself.
    pub fn is_sure(&self) -> bool {
        self.is_proven() && self.is_known()
    }

    pub fn is_known_person(&self) -> bool {
        matches!(self.facts.sender.relation, Relation::KnownPerson { .. })
    }

    pub fn is_important(&self) -> bool {
        self.organisation
            .as_ref()
            .is_some_and(|organisation| organisation.is_important)
            || self.decisions.marks_organisation
    }

    /// An organisation whose new texts must not pass unseen.
    pub fn matters(&self) -> bool {
        self.is_important()
            || self
                .organisation
                .as_ref()
                .is_some_and(|organisation| organisation.sends_infrastructure)
            || (self.facts.kind == MailKind::Infrastructure
                && matches!(self.facts.sender.party, Party::Organisation(_))
                // Offers of cheap servers fill the spam folder of the provider.
                && (!self.is_in_spam_folder() || self.is_known()))
    }

    pub fn is_in_spam_folder(&self) -> bool {
        self.evidence.found_in == FoundIn::Spam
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
    /// may happen stands before the accusation that most subjects begin with.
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
        losses.sort_by_key(|(loss, _)| *loss == Loss::Abuse);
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
            .filter(move |(deadline, _)| match (deadline.at, from) {
                (Some(due), Some(from)) => {
                    let is_span = matches!(
                        deadline.basis,
                        DeadlineBasis::AtOnce | DeadlineBasis::Within { .. }
                    );
                    is_span
                        || due >= from
                        || deadline.other_reading.is_some_and(|other| other >= from)
                }
                _ => true,
            })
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

    /// A receipt in the words of one, in answer to a mail of the user. The mark
    /// of a machine alone proves nothing about its text.
    pub fn is_worded_receipt_for_me(&self) -> bool {
        self.facts.answers.is_some()
            && self.is_mere_receipt()
            && self.facts.text.automatic != Some(AutomaticAnswer::Other)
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

    /// The words of a finding. A range that does not fit loses the words, not
    /// the finding.
    pub fn quote(&self, source: SourceRange) -> String {
        let words = self
            .evidence
            .content
            .text_of(source.part)
            .and_then(|text| text.get(source.start..source.end))
            .unwrap_or(&self.evidence.content.subject);
        let words = crate::domain::mask::one_line(words);
        crate::domain::mask::within(&words, MAX_QUOTE).to_owned()
    }

    pub fn quoted(&self, rule: Rule, source: SourceRange) -> Reason {
        Reason {
            rule,
            value: ReasonValue::Quote(self.quote(source)),
            source: Some(source),
        }
    }
}

/// "The ticket has been closed" is news, not a threat.
fn is_ending(facts: &Facts, loss: Loss, source: SourceRange) -> bool {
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
