//! Runs the rules in order over one message.

use std::sync::Arc;

use letter_core::{Gap, PortError};

mod pictures;
mod reading;

pub(crate) use reading::own_names;

use crate::{
    domain::{
        addresses::addresses,
        cases,
        figures::figures,
        mask::{CHANGING, Masker},
        organisation::host_labels,
        pairs::StateReading,
        place::{self, context::Context, kind::kind_of, marks::marks},
        rules::choose_appointment,
        sender::last_hop,
        spam,
        texts::prints,
    },
    model::{
        evidence::{Evidence, FoundIn},
        facts::{Facts, MailKind, SenderFacts, TextFacts},
        finding::What,
        history::Observation,
        parties::Party,
        placement::Placement,
        sender::{Relation, Standing},
        spam::are_enough,
        text::TextPrint,
    },
    ports::{
        approvals::Approvals,
        history::History,
        ledger::Ledger,
        rules::{LanguageRules, SenderRules},
        second_opinion::SecondOpinion,
    },
};

/// Takes a message from what is known about it to its place. It only asks the
/// ports; the program writes the results, in the order that survives a crash.
pub struct Triage {
    language: Arc<dyn LanguageRules>,
    senders: Arc<dyn SenderRules>,
    history: Arc<dyn History>,
    ledger: Arc<dyn Ledger>,
    approvals: Option<Arc<dyn Approvals>>,
    second_opinion: Option<Arc<dyn SecondOpinion>>,
}

/// Earlier mails with one text that show a program.
const REPEATED: u32 = 2;
/// The most frequent texts of a sender that are looked at.
const MOST_REPEATED: usize = 10;

impl Triage {
    /// Raised with every change of a rule, a word list or a mask, so that
    /// stored places can be computed again.
    pub const RULE_VERSION: u32 = 24;

    pub fn new(
        language: Arc<dyn LanguageRules>,
        senders: Arc<dyn SenderRules>,
        history: Arc<dyn History>,
        ledger: Arc<dyn Ledger>,
    ) -> Self {
        Self {
            language,
            senders,
            history,
            ledger,
            approvals: None,
            second_opinion: None,
        }
    }

    /// Lets approved texts and newsletters become quiet. Without it nothing
    /// ever does.
    pub fn with_approvals(mut self, approvals: Arc<dyn Approvals>) -> Self {
        self.approvals = Some(approvals);
        self
    }

    /// Lets another reader look at mail the rules have nothing against. It only
    /// brings mail into sight and never lets any pass.
    pub fn with_second_opinion(mut self, reader: Arc<dyn SecondOpinion>) -> Self {
        self.second_opinion = Some(reader);
        self
    }

    /// Finds out what the message says and who sent it.
    pub fn read(&self, evidence: &Evidence) -> Result<Facts, PortError> {
        let content = &evidence.content;
        let objects = self.ledger.own_objects()?;
        let sender = self.senders.check(evidence, self.history.as_ref())?;
        let text = self.language.read(evidence, &objects);
        let names = own_names(evidence);
        let mut masker = Masker::new(
            names
                .iter()
                .copied()
                .chain(objects.iter().map(|object| object.value.as_str()))
                .chain(host_labels(&sender.address)),
        );
        if sender.standing != Standing::Proven {
            masker = masker.keep_stems();
        }
        let mut prints = prints(content, &sender, &text.findings, &masker);
        if sender.standing == Standing::Proven {
            for (print, part) in prints.iter_mut().zip(&content.alternatives) {
                let is_mine = |email: &str| evidence.receiver.is_mine(email);
                let found = addresses(part, &sender.address, is_mine);
                print.addresses = found.into_iter().map(|(address, _)| address).collect();
            }
        }
        let is_answer_known = evidence.thread.answers.is_some();
        let reported = reading::state(evidence, &objects);
        let mut kind = kind_of(content, &sender, &text);
        if kind == MailKind::Person && self.repeats_itself(evidence, &sender, &prints)? {
            kind = MailKind::Unknown;
        }
        Ok(Facts {
            kind,
            prints,
            is_addressed_to_me: reading::is_addressed_to_me(evidence),
            recipients: u32::try_from(content.recipients().count()).unwrap_or(u32::MAX),
            is_bulk: content.is_bulk(),
            answers: evidence.thread.answers.as_ref().map(|sent| sent.sent_at),
            appointment: choose_appointment(evidence),
            failure: content
                .failure
                .clone()
                .map(|failure| (failure, is_answer_known)),
            gaps: self.gaps(evidence, &sender, &text)?,
            has_unclear_state: reported == StateReading::Unclear,
            state: reported.notice(),
            figures: content.alternatives.first().map_or_else(Vec::new, figures),
            spam_signs: spam::signs(evidence, &sender),
            marks: marks(evidence, &sender),
            sender,
            text,
        })
    }

    /// "Build 2000 passed", "Build 2001 passed": whoever sends one text again
    /// and again with another number is a program, whatever the address. People
    /// share a domain with such programs, so the name has to be the same.
    fn repeats_itself(
        &self,
        evidence: &Evidence,
        sender: &SenderFacts,
        prints: &[TextPrint],
    ) -> Result<bool, PortError> {
        let is_somebody = matches!(sender.party, Party::Person(_))
            || matches!(sender.relation, Relation::KnownPerson { .. })
            || evidence.thread.answers.is_some();
        let Some(print) = prints.first().filter(|_| !is_somebody) else {
            return Ok(false);
        };
        let known = self
            .history
            .texts_of(&sender.party, evidence.seen_from(), MOST_REPEATED)?;
        Ok(known.iter().any(|text| {
            text.count >= REPEATED
                && text.print.sender_name == print.sender_name
                && text.print.subject_mask.contains(CHANGING)
        }))
    }

    fn gaps(
        &self,
        evidence: &Evidence,
        sender: &SenderFacts,
        text: &TextFacts,
    ) -> Result<Vec<Gap>, PortError> {
        let mut gaps = reading::gaps(evidence, text);
        let is_important = match &sender.party {
            Party::Organisation(id) => self
                .ledger
                .organisation(id.as_str())?
                .is_some_and(|organisation| organisation.is_important),
            Party::Person(_) => false,
        };
        if is_important || matches!(sender.relation, Relation::KnownPerson { .. }) {
            let earlier = pictures::seen_before(evidence, &sender.party, self.history.as_ref())?;
            gaps.extend(pictures::gaps(&evidence.content, &earlier));
        }
        Ok(gaps)
    }

    /// Whether only older rules made the case of this mail. It can be taken out
    /// and placed like news.
    pub fn is_outgrown(&self, evidence: &Evidence, facts: &Facts) -> Result<bool, PortError> {
        cases::is_outgrown(evidence, facts, self.ledger.as_ref())
    }

    /// Decides where the message stands. It reads cases, decisions and history
    /// as of the arrival and writes nothing, so it may run again at any time.
    pub fn place(&self, evidence: &Evidence, facts: &Facts) -> Result<Placement, PortError> {
        let approvals = match &self.approvals {
            Some(approvals) => approvals.approvals_of(&facts.sender.party, evidence.seen_from())?,
            None => Vec::new(),
        };
        let mut context = Context::gather(
            evidence,
            facts,
            self.history.as_ref(),
            self.ledger.as_ref(),
            &approvals,
        )?;
        if self.approvals.is_none() {
            context.decisions.bulk = None;
        }
        let mut decided = place::decide(&context, self.ledger.as_ref())?;
        if let Some(reader) = &self.second_opinion {
            decided = place::read_again(
                &mut context,
                decided,
                self.ledger.as_ref(),
                reader.as_ref(),
                self.history.as_ref(),
            )?;
        }
        tracing::debug!(
            key = %evidence.key,
            place = ?decided.place,
            rule = ?decided.reasons.first().map(|reason| reason.rule),
            "placed a message"
        );
        Ok(Placement {
            place: decided.place,
            reasons: decided.reasons,
            rule_version: Self::RULE_VERSION,
            case: decided.case,
            alert: decided.alert,
            group: decided.group,
            gate: decided.gate,
        })
    }

    /// What the message teaches the history.
    pub fn observation(&self, evidence: &Evidence, facts: &Facts) -> Observation {
        let is_received = !evidence.is_outgoing;
        // Spam must not earn a relation by repetition, whoever signs it.
        let is_spam = evidence.found_in == FoundIn::Spam || are_enough(&facts.spam_signs);
        let is_proven = is_received && facts.sender.standing == Standing::Proven && !is_spam;
        Observation {
            key: evidence.key.clone(),
            at: evidence.seen_from(),
            party: facts.sender.party.clone(),
            address: facts.sender.address.clone(),
            is_proven,
            hop: (is_received && !is_spam)
                .then(|| last_hop(evidence))
                .flatten(),
            // Nor may it, or a forgery, make its sender a provider whose texts
            // are watched.
            is_infrastructure: is_received
                && facts.kind == MailKind::Infrastructure
                && !is_spam
                && is_believable(evidence, facts),
            names_mine: is_received
                && facts
                    .text
                    .findings
                    .iter()
                    .any(|finding| finding.counts && matches!(finding.what, What::Names(_))),
            prints: if is_received {
                facts.prints.clone()
            } else {
                Vec::new()
            },
            figures: if is_proven {
                facts.figures.iter().map(|found| found.figure).collect()
            } else {
                Vec::new()
            },
            written_to: if is_received {
                Vec::new()
            } else {
                reading::written_to(evidence)
            },
        }
    }
}

/// Proven, or known by its route where the server checks nobody.
fn is_believable(evidence: &Evidence, facts: &Facts) -> bool {
    let sender = &facts.sender;
    sender.standing == Standing::Proven
        || (sender.standing == Standing::NotConfirmed
            && evidence.receiver.has_no_results
            && sender.relation.is_known())
}
