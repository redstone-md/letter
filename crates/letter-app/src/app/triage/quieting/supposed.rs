//! The decisions as they would stand if the user agreed. The gate itself then
//! says what would be quiet, so the preview cannot promise anything else.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Approval, ApprovalId, Approvals, ApprovedText, Case, CaseChange, CaseId, CaseState,
    ClosedBy, DecidedBy, Decision, DecisionId, Ledger, MessageKey, NewApproval, NewDecision,
    Organisation, OrganisationId, OwnObject, Party, PortError, Target,
};
use letter_work::WorkStore;

/// What the user is asked to agree to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Consent {
    Texts(Party, Vec<ApprovedText>),
    /// One newsletter, one address that sends them, or all of them.
    Newsletter(Target),
}

/// Never the number of a decision that was written down.
const SUPPOSED: DecisionId = DecisionId(i64::MAX);

/// Reads what is stored with one consent more, and writes nothing.
pub(super) struct Supposed {
    work: Arc<WorkStore>,
    consent: Consent,
    at: DateTime<Utc>,
}

impl Supposed {
    pub fn new(work: Arc<WorkStore>, consent: Consent, at: DateTime<Utc>) -> Self {
        Self { work, consent, at }
    }

    fn approvals(&self) -> Vec<Approval> {
        let Consent::Texts(party, texts) = &self.consent else {
            return Vec::new();
        };
        let numbered = (0_i64..).zip(texts);
        let approvals = numbered.map(|(index, text)| Approval {
            id: ApprovalId(i64::MAX - index),
            decision: SUPPOSED,
            at: self.at,
            act: Act::Quiet,
            party: party.clone(),
            text: text.clone(),
            trial_until: None,
        });
        approvals.collect()
    }
}

impl Approvals for Supposed {
    fn approve(&self, _: DateTime<Utc>, _: &NewApproval) -> Result<DecisionId, PortError> {
        Err(untouched())
    }

    fn approvals_of(&self, party: &Party, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError> {
        let mut approvals = self.approvals();
        approvals.extend(self.work.approvals_of(party, now)?);
        Ok(approvals)
    }

    fn approvals(&self, now: DateTime<Utc>) -> Result<Vec<Approval>, PortError> {
        self.work.approvals(now)
    }
}

impl Ledger for Supposed {
    fn case(&self, id: CaseId) -> Result<Option<Case>, PortError> {
        self.work.case(id)
    }

    fn case_of(&self, message: &MessageKey) -> Result<Option<Case>, PortError> {
        self.work.case_of(message)
    }

    fn case_of_copy(
        &self,
        message: &MessageKey,
        closed_since: DateTime<Utc>,
    ) -> Result<Option<Case>, PortError> {
        self.work.case_of_copy(message, closed_since)
    }

    fn case_numbered(&self, party: &Party, number: &str) -> Result<Option<Case>, PortError> {
        self.work.case_numbered(party, number)
    }

    fn open_about(&self, party: &Party, matter: &str) -> Result<Vec<Case>, PortError> {
        self.work.open_about(party, matter)
    }

    fn case_of_invitation(&self, uid: &str) -> Result<Option<Case>, PortError> {
        self.work.case_of_invitation(uid)
    }

    fn is_answered_here(
        &self,
        case: CaseId,
        message_id: Option<&str>,
        at: DateTime<Utc>,
    ) -> Result<bool, PortError> {
        self.work.is_answered_here(case, message_id, at)
    }

    fn cases(&self, state: CaseState, since: DateTime<Utc>) -> Result<Vec<Case>, PortError> {
        self.work.cases(state, since)
    }

    fn apply(
        &self,
        _: &MessageKey,
        _: DateTime<Utc>,
        _: &CaseChange,
    ) -> Result<Option<CaseId>, PortError> {
        Err(untouched())
    }

    fn set_state(
        &self,
        _: CaseId,
        _: CaseState,
        _: ClosedBy,
        _: DateTime<Utc>,
    ) -> Result<(), PortError> {
        Err(untouched())
    }

    fn rename(&self, _: CaseId, _: &str) -> Result<(), PortError> {
        Err(untouched())
    }

    fn detach(&self, _: &MessageKey) -> Result<(), PortError> {
        Err(untouched())
    }

    fn decide(&self, _: DateTime<Utc>, _: &NewDecision) -> Result<DecisionId, PortError> {
        Err(untouched())
    }

    fn undo(&self, _: DecisionId, _: DateTime<Utc>) -> Result<(), PortError> {
        Err(untouched())
    }

    fn decision(&self, target: &Target) -> Result<Option<Decision>, PortError> {
        match &self.consent {
            Consent::Newsletter(newsletter) if newsletter == target => Ok(Some(Decision {
                id: SUPPOSED,
                at: self.at,
                content: NewDecision {
                    by: DecidedBy::You,
                    act: Act::Quiet,
                    target: target.clone(),
                },
                undone_at: None,
            })),
            _ => self.work.decision(target),
        }
    }

    fn text_decisions(&self, party: &Party) -> Result<Vec<Decision>, PortError> {
        self.work.text_decisions(party)
    }

    fn journal(&self, limit: usize) -> Result<Vec<Decision>, PortError> {
        self.work.journal(limit)
    }

    fn organisation(&self, domain: &str) -> Result<Option<Organisation>, PortError> {
        self.work.organisation(domain)
    }

    fn organisations(&self) -> Result<Vec<Organisation>, PortError> {
        self.work.organisations()
    }

    fn save_organisation(&self, _: &Organisation) -> Result<(), PortError> {
        Err(untouched())
    }

    fn join_domain(&self, _: &OrganisationId, _: &str) -> Result<(), PortError> {
        Err(untouched())
    }

    fn own_objects(&self) -> Result<Vec<OwnObject>, PortError> {
        self.work.own_objects()
    }

    fn save_own_object(&self, _: &OwnObject) -> Result<(), PortError> {
        Err(untouched())
    }

    fn remove_own_object(&self, _: &OwnObject) -> Result<(), PortError> {
        Err(untouched())
    }
}

fn untouched() -> PortError {
    PortError::unavailable("a preview changes nothing")
}
