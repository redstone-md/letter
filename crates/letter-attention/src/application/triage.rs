//! Runs the rules in order over one message.

use std::sync::Arc;

use letter_core::{ContentMark, Gap, MessageContent, PortError};

mod pictures;
mod reading;

pub(crate) use reading::own_names;

use crate::{
    domain::{
        amount::names_amount,
        mask::Masker,
        place::{
            self,
            context::Context,
            kind::{has_one_time_code, kind_of},
        },
        rules::choose_appointment,
        sender::last_hop,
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
    },
    ports::{
        approvals::Approvals,
        history::History,
        ledger::Ledger,
        rules::{LanguageRules, SenderRules},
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
}

impl Triage {
    /// Raised with every change of a rule, a word list or a mask, so that
    /// stored places can be computed again.
    pub const RULE_VERSION: u32 = 4;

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
        }
    }

    /// Lets approved texts and newsletters become quiet. Without it nothing
    /// ever does.
    pub fn with_approvals(mut self, approvals: Arc<dyn Approvals>) -> Self {
        self.approvals = Some(approvals);
        self
    }

    /// Finds out what the message says and who sent it.
    pub fn read(&self, evidence: &Evidence) -> Result<Facts, PortError> {
        let content = &evidence.content;
        let objects = self.ledger.own_objects()?;
        let sender = self.senders.check(evidence, self.history.as_ref())?;
        let text = self.language.read(evidence, &objects);
        let names = own_names(evidence);
        let masker = Masker::new(
            names
                .iter()
                .copied()
                .chain(objects.iter().map(|object| object.value.as_str())),
        );
        let is_answer_known = evidence.thread.answers.is_some();
        Ok(Facts {
            kind: kind_of(content, &sender, &text),
            prints: prints(content, &sender.party, &masker),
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
            state: reading::state(evidence, &objects),
            marks: marks(content),
            sender,
            text,
        })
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
        let decided = place::decide(&context, self.ledger.as_ref())?;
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
        Observation {
            key: evidence.key.clone(),
            at: evidence.seen_from(),
            party: facts.sender.party.clone(),
            address: facts.sender.address.clone(),
            // Spam that signs its mail must not earn a relation by repetition.
            is_proven: is_received
                && facts.sender.standing == Standing::Proven
                && evidence.found_in != FoundIn::Spam,
            hop: is_received.then(|| last_hop(evidence)).flatten(),
            // Nor may it, or a forgery, make its sender a provider whose texts
            // are watched.
            is_infrastructure: is_received
                && facts.kind == MailKind::Infrastructure
                && evidence.found_in != FoundIn::Spam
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
            written_to: if is_received {
                Vec::new()
            } else {
                reading::written_to(evidence)
            },
        }
    }
}

/// What people search for in the text.
fn marks(content: &MessageContent) -> Vec<ContentMark> {
    [
        (ContentMark::Code, has_one_time_code(content)),
        (ContentMark::Amount, names_amount(content)),
    ]
    .into_iter()
    .filter_map(|(mark, is_there)| is_there.then_some(mark))
    .collect()
}

/// Proven, or known by its route where the server checks nobody.
fn is_believable(evidence: &Evidence, facts: &Facts) -> bool {
    let sender = &facts.sender;
    sender.standing == Standing::Proven
        || (sender.standing == Standing::NotConfirmed
            && evidence.receiver.has_no_results
            && sender.relation.is_known())
}
