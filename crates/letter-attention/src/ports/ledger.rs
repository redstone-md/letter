use chrono::{DateTime, Utc};
use letter_core::{MessageKey, PortError};

use crate::model::{
    case::{Case, CaseChange, CaseId, CaseState, ClosedBy},
    decision::{Decision, DecisionId, NewDecision, Target},
    parties::{Organisation, OrganisationId, OwnObject, Party},
};

/// Cases, decisions, organisations and the user's own objects.
pub trait Ledger: Send + Sync {
    // Cases

    fn case(&self, id: CaseId) -> Result<Option<Case>, PortError>;

    fn case_of(&self, message: &MessageKey) -> Result<Option<Case>, PortError>;

    /// The case of the same mail in any account, an open one first. A closed
    /// one counts when that happened since the given date. It is asked for
    /// every mail that would open a case, so it must not read all of them.
    fn case_of_copy(
        &self,
        message: &MessageKey,
        closed_since: DateTime<Utc>,
    ) -> Result<Option<Case>, PortError>;

    /// The newest case of the party with this number, in any state.
    fn case_numbered(&self, party: &Party, number: &str) -> Result<Option<Case>, PortError>;

    /// The cases of the party that need the user, have no number and stand for
    /// this matter, oldest first. Like `case_of_copy` it is asked for every mail
    /// that would open a case.
    fn open_about(&self, party: &Party, matter: &str) -> Result<Vec<Case>, PortError>;

    /// The case of an invitation, in any state.
    fn case_of_invitation(&self, uid: &str) -> Result<Option<Case>, PortError>;

    /// Whether a mail of the user was written in Letter as an answer to this
    /// case. The user said there what becomes of the case, so the copy among the
    /// sent mail has no say in it, however often it is judged. A provider may
    /// give the copy another Message-ID; then the moment tells it.
    fn is_answered_here(
        &self,
        case: CaseId,
        message_id: Option<&str>,
        at: DateTime<Utc>,
    ) -> Result<bool, PortError>;

    /// Every case in this state. `Done` is limited to those closed since the
    /// given date.
    fn cases(&self, state: CaseState, closed_since: DateTime<Utc>) -> Result<Vec<Case>, PortError>;

    /// Carries out what a message does to the cases and returns the case it
    /// belongs to. A message belongs to one case at most: applying `Open`
    /// again for the same key updates the case it opened and never reopens one
    /// that the user has closed since.
    fn apply(
        &self,
        message: &MessageKey,
        at: DateTime<Utc>,
        change: &CaseChange,
    ) -> Result<Option<CaseId>, PortError>;

    fn set_state(
        &self,
        id: CaseId,
        state: CaseState,
        by: ClosedBy,
        at: DateTime<Utc>,
    ) -> Result<(), PortError>;

    fn rename(&self, id: CaseId, title: &str) -> Result<(), PortError>;

    /// Takes a message out of its case, and the case with it when it was the
    /// only one ("not a case").
    fn detach(&self, message: &MessageKey) -> Result<(), PortError>;

    // Decisions

    /// Appends a decision. The latest one for a target counts.
    fn decide(&self, at: DateTime<Utc>, decision: &NewDecision) -> Result<DecisionId, PortError>;

    /// Marks a decision as taken back; the earlier one for its target counts
    /// again.
    fn undo(&self, id: DecisionId, at: DateTime<Utc>) -> Result<(), PortError>;

    /// The decision that counts for a target now.
    fn decision(&self, target: &Target) -> Result<Option<Decision>, PortError>;

    /// Decisions about any text of the party that count now, for the loose
    /// match of "always bring forward" and for naming a changed text.
    fn text_decisions(&self, party: &Party) -> Result<Vec<Decision>, PortError>;

    /// The newest decisions, taken back or not.
    fn journal(&self, limit: usize) -> Result<Vec<Decision>, PortError>;

    // Organisations and objects

    /// The organisation that owns a registrable domain, also a joined one.
    fn organisation(&self, domain: &str) -> Result<Option<Organisation>, PortError>;

    fn organisations(&self) -> Result<Vec<Organisation>, PortError>;

    fn save_organisation(&self, organisation: &Organisation) -> Result<(), PortError>;

    /// Lets a registrable domain belong to an organisation.
    fn join_domain(&self, organisation: &OrganisationId, domain: &str) -> Result<(), PortError>;

    fn own_objects(&self) -> Result<Vec<OwnObject>, PortError>;

    fn save_own_object(&self, object: &OwnObject) -> Result<(), PortError>;

    fn remove_own_object(&self, object: &OwnObject) -> Result<(), PortError>;
}
