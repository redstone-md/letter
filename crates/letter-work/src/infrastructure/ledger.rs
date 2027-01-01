//! `Ledger`: hands each question to the tables it belongs to, one transaction
//! for each write.

use chrono::{DateTime, Utc};
use letter_attention::{
    Case, CaseChange, CaseId, CaseState, ClosedBy, Decision, DecisionId, Ledger, MessageKey,
    NewDecision, Organisation, OrganisationId, OwnObject, Party, PortError, Target,
};

use super::{
    case_changes::CaseChanges, cases::Cases, decisions::Decisions, organisations::Organisations,
};
use crate::store::WorkStore;

impl Ledger for WorkStore {
    fn case(&self, id: CaseId) -> Result<Option<Case>, PortError> {
        self.read(|work| Cases(work).get(id))
    }

    fn case_of(&self, message: &MessageKey) -> Result<Option<Case>, PortError> {
        self.read(|work| Cases(work).of(message))
    }

    fn case_of_copy(
        &self,
        message: &MessageKey,
        closed_since: DateTime<Utc>,
    ) -> Result<Option<Case>, PortError> {
        self.read(|work| Cases(work).of_copy(message, closed_since))
    }

    fn case_numbered(&self, party: &Party, number: &str) -> Result<Option<Case>, PortError> {
        self.read(|work| Cases(work).numbered(party, number))
    }

    fn open_about(&self, party: &Party, matter: &str) -> Result<Vec<Case>, PortError> {
        self.read(|work| Cases(work).open_about(party, matter))
    }

    fn case_of_invitation(&self, uid: &str) -> Result<Option<Case>, PortError> {
        self.read(|work| Cases(work).of_invitation(uid))
    }

    fn is_answered_here(
        &self,
        case: CaseId,
        message_id: Option<&str>,
        at: DateTime<Utc>,
    ) -> Result<bool, PortError> {
        self.read(|work| Cases(work).is_answered_here(case, message_id, at))
    }

    fn cases(&self, state: CaseState, closed_since: DateTime<Utc>) -> Result<Vec<Case>, PortError> {
        self.read(|work| Cases(work).in_state(state, closed_since))
    }

    fn apply(
        &self,
        message: &MessageKey,
        at: DateTime<Utc>,
        change: &CaseChange,
    ) -> Result<Option<CaseId>, PortError> {
        self.write(|work| CaseChanges(work).apply(message, at, change, None))
    }

    fn set_state(
        &self,
        id: CaseId,
        state: CaseState,
        by: ClosedBy,
        at: DateTime<Utc>,
    ) -> Result<(), PortError> {
        self.write(|work| Cases(work).set_state(id, state, by, at))
    }

    fn rename(&self, id: CaseId, title: &str) -> Result<(), PortError> {
        self.write(|work| Cases(work).rename(id, title))
    }

    fn detach(&self, message: &MessageKey) -> Result<(), PortError> {
        self.write(|work| Cases(work).detach(message))
    }

    fn decide(&self, at: DateTime<Utc>, decision: &NewDecision) -> Result<DecisionId, PortError> {
        self.write(|work| Decisions(work).append(at, decision))
    }

    fn undo(&self, id: DecisionId, at: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| Decisions(work).undo(id, at))
    }

    fn decision(&self, target: &Target) -> Result<Option<Decision>, PortError> {
        self.read(|work| Decisions(work).latest(target))
    }

    fn text_decisions(&self, party: &Party) -> Result<Vec<Decision>, PortError> {
        self.read(|work| Decisions(work).about_texts_of(party))
    }

    fn journal(&self, limit: usize) -> Result<Vec<Decision>, PortError> {
        self.read(|work| Decisions(work).journal(limit))
    }

    fn organisation(&self, domain: &str) -> Result<Option<Organisation>, PortError> {
        self.read(|work| Organisations(work).of_domain(domain))
    }

    fn organisations(&self) -> Result<Vec<Organisation>, PortError> {
        self.read(|work| Organisations(work).all())
    }

    fn save_organisation(&self, organisation: &Organisation) -> Result<(), PortError> {
        self.write(|work| Organisations(work).save(organisation))
    }

    fn join_domain(&self, organisation: &OrganisationId, domain: &str) -> Result<(), PortError> {
        self.write(|work| Organisations(work).join(organisation, domain))
    }

    fn own_objects(&self) -> Result<Vec<OwnObject>, PortError> {
        self.read(|work| Organisations(work).own_objects())
    }

    fn save_own_object(&self, object: &OwnObject) -> Result<(), PortError> {
        self.write(|work| Organisations(work).save_own_object(object))
    }

    fn remove_own_object(&self, object: &OwnObject) -> Result<(), PortError> {
        self.write(|work| Organisations(work).remove_own_object(object))
    }
}
