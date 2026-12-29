//! The preview before mail is made quiet, from the examples to an approval.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use letter_core::{CalendarMethod, PortError};

use super::triage::own_names;
use crate::{
    domain::{
        families::{ENOUGH, Member, families},
        gate,
        mask::Masker,
        organisation::host_labels,
        place::context::{is_ahead, is_ending},
        sentences,
    },
    model::{
        approval::{Approval, ApprovedText},
        decision::Act,
        finding::What,
        incident::{ServiceState, Topic},
        parties::Party,
        proposal::{Example, Hindrance, ProposedText, QuietProposal, StaysVisible},
        sender::{Relation, Standing},
        text::TextKey,
    },
    ports::approvals::Approvals,
};

/// The newest mails of a party that are read; more change nothing.
const MOST_EXAMPLES: usize = 5_000;

/// The mails that end a trouble, by the pair of words they belong to.
type Ends = BTreeMap<Topic, BTreeSet<TextKey>>;

/// Shows what "make mail like this quiet" would do before it does anything.
pub struct QuietPreview {
    approvals: Arc<dyn Approvals>,
}

impl QuietPreview {
    pub fn new(approvals: Arc<dyn Approvals>) -> Self {
        Self { approvals }
    }

    /// Divides mail of one party into texts that can be approved and mail that
    /// stays in sight. What is quiet already is left out.
    pub fn propose(&self, party: &Party, examples: &[Example]) -> Result<QuietProposal, PortError> {
        let received = examples.iter().filter(|it| !it.evidence.is_outgoing);
        let mut examples: Vec<&Example> = received.collect();
        examples.sort_by_key(|example| Reverse(example.evidence.seen_from()));
        examples.truncate(MOST_EXAMPLES);
        let read_since = examples.last().map(|it| it.evidence.seen_from());
        let approvals = match examples.first() {
            Some(newest) => {
                let now = newest.evidence.seen_from();
                self.approvals.approvals_of(party, now)?
            }
            None => Vec::new(),
        };
        let ends = ends(&examples);
        let mut others = Vec::new();
        let mut members = Vec::new();
        for example in &examples {
            if is_quiet(example, &approvals) {
                continue;
            }
            match read(example, &examples) {
                Ok(member) => members.push(member),
                Err(why) => others.push(stays(example, why)),
            }
        }
        let mut texts = Vec::new();
        for family in families(members) {
            if family.iter().all(|member| may_raise(member.example)) {
                // Each of them would come forward, whatever is approved.
                let raised = family.iter();
                others.extend(raised.map(|it| stays(it.example, Hindrance::Raised)));
            } else {
                texts.push(proposed(&family, &ends));
            }
        }
        texts.sort_by_key(|text| Reverse(text.messages.len()));
        Ok(QuietProposal {
            party: party.clone(),
            read_since,
            texts,
            others,
        })
    }
}

fn proposed(family: &[Member], ends: &Ends) -> ProposedText {
    let newest = family.first().map(|member| member.example);
    let print = newest.and_then(|example| example.facts.prints.first());
    let state = newest.and_then(|example| example.facts.state.as_ref());
    let ended_by = state
        .filter(|notice| notice.state == ServiceState::Trouble)
        .and_then(|notice| ends.get(&notice.topic));
    let parts = sentences::bounds(family);
    let prints = || family.iter().flat_map(|member| member.prints());
    let files = prints().flat_map(|print| print.file_types.iter().cloned());
    let names = prints().filter_map(|print| print.sender_name.clone());
    let keys = prints().map(|print| print.key.clone());
    let text = ApprovedText {
        label: newest.map_or_else(String::new, |it| it.evidence.content.subject.clone()),
        subject_mask: print.map_or_else(String::new, |it| it.subject_mask.clone()),
        sender_names: Vec::from_iter(BTreeSet::from_iter(names)),
        keys: Vec::from_iter(BTreeSet::from_iter(keys)),
        file_types: Vec::from_iter(BTreeSet::from_iter(files)),
        state: state.map(|notice| notice.state),
        ended_by: ended_by.into_iter().flatten().cloned().collect(),
        parts,
    };
    let hindrance = hindrance(&text, family);
    ProposedText {
        messages: family
            .iter()
            .map(|member| member.example.evidence.key.clone())
            .collect(),
        sentences: sentences::proposed(family, &text.parts),
        is_ticked: hindrance.is_none(),
        hindrance,
        text,
    }
}

/// What cannot be ticked comes before what the user may tick.
fn hindrance(text: &ApprovedText, family: &[Member]) -> Option<Hindrance> {
    let speaks = |member: &Member| gate::speaks_for_itself(text, &member.example.facts).is_ok();
    if !family.iter().all(speaks) {
        Some(Hindrance::PointsElsewhere)
    } else if family.iter().any(|it| it.example.facts.has_unclear_state) {
        Some(Hindrance::UnclearState)
    } else if text.state == Some(ServiceState::Trouble) && text.ended_by.is_empty() {
        Some(Hindrance::UnknownEnd)
    } else if family.iter().any(|member| may_raise(member.example)) {
        Some(Hindrance::Raised)
    } else {
        (family.len() < ENOUGH).then_some(Hindrance::SeenRarely)
    }
}

/// An example that can take part in an approval at all.
fn read<'a>(example: &'a Example, all: &[&Example]) -> Result<Member<'a>, Hindrance> {
    if example.facts.sender.standing != Standing::Proven {
        return Err(Hindrance::NotProven);
    }
    if !example.facts.gaps.is_empty() || !gate::is_complete(&example.facts) {
        return Err(Hindrance::NotRead);
    }
    // The prints were made with the user's servers, and the findings name them.
    let findings = all.iter().flat_map(|it| &it.facts.text.findings);
    let servers = findings.filter_map(|finding| match &finding.what {
        What::Names(object) => Some(object.value.as_str()),
        _ => None,
    });
    let names = own_names(&example.evidence).into_iter().chain(servers);
    let masker = Masker::new(names.chain(host_labels(&example.facts.sender.address)));
    Member::read(example, &masker).ok_or(Hindrance::NotRead)
}

/// The latest word about a text counts: one that was made visible again may be
/// asked about again.
fn is_quiet(example: &Example, approvals: &[Approval]) -> bool {
    let at = example.evidence.seen_from();
    let approved = gate::Approved::find(approvals, &example.facts, at);
    let decision = approved.decision;
    decision.is_some_and(|decision| decision.content.act == Act::Quiet)
}

fn ends(examples: &[&Example]) -> Ends {
    let mut ends = Ends::new();
    for example in examples {
        let facts = &example.facts;
        if let Some(notice) = &facts.state
            && notice.state == ServiceState::Normal
            && facts.sender.standing == Standing::Proven
            && gate::is_complete(facts)
        {
            let keys = facts.prints.iter().map(|print| print.key.clone());
            ends.entry(notice.topic).or_default().extend(keys);
        }
    }
    ends
}

fn stays(example: &Example, why: Hindrance) -> StaysVisible {
    StaysVisible {
        message: example.evidence.key.clone(),
        subject: example.evidence.content.subject.clone(),
        why,
    }
}

/// Whether something in the mail brings it forward by itself. The rules decide
/// for each mail when it comes; the preview only must not promise too much.
fn may_raise(example: &Example) -> bool {
    let facts = &example.facts;
    let from = Some(example.evidence.seen_from());
    let is_invitation = facts.appointment.as_ref().is_some_and(|part| {
        matches!(
            part.method,
            CalendarMethod::Request | CalendarMethod::Cancel
        )
    });
    facts.failure.is_some()
        || facts.answers.is_some()
        || is_invitation
        || matches!(facts.sender.relation, Relation::KnownPerson { .. })
        || facts
            .text
            .findings
            .iter()
            .any(|finding| match &finding.what {
                What::Loss(loss) => !is_ending(facts, *loss, finding.source),
                What::Deadline(deadline) => is_ahead(deadline, from),
                What::Demand => !finding.counts,
                What::SeeQuote => true,
                _ => false,
            })
}
