//! A ledger that knows organisations and own objects and nothing else.

use chrono::{DateTime, Utc};
use letter_attention::{
    AnswerWay, Case, CaseChange, CaseId, CaseState, ClosedBy, Decision, DecisionId, Ledger,
    MessageKey, NewDecision, Organisation, OrganisationId, OwnObject, Party, PortError, Target,
};

type Answer<T> = Result<T, PortError>;

#[derive(Default)]
pub struct Book {
    pub organisations: Vec<Organisation>,
    pub objects: Vec<OwnObject>,
}

pub fn organisation(domains: &[&str], is_important: bool) -> Organisation {
    Organisation {
        id: OrganisationId::new(domains[0]),
        name: "Host Nord".into(),
        domains: domains.iter().map(|domain| (*domain).into()).collect(),
        is_important,
        may_wake: false,
        sends_infrastructure: true,
        panel: None,
        answer_way: AnswerWay::Unknown,
    }
}

fn read_only<T>() -> Answer<T> {
    Err(PortError::NotFound("a place to write".into()))
}

impl Ledger for Book {
    fn organisation(&self, domain: &str) -> Answer<Option<Organisation>> {
        let known = self
            .organisations
            .iter()
            .find(|known| known.domains.iter().any(|own| own == domain));
        Ok(known.cloned())
    }
    fn organisations(&self) -> Answer<Vec<Organisation>> {
        Ok(self.organisations.clone())
    }
    fn own_objects(&self) -> Answer<Vec<OwnObject>> {
        Ok(self.objects.clone())
    }
    fn case(&self, _: CaseId) -> Answer<Option<Case>> {
        Ok(None)
    }
    fn case_of(&self, _: &MessageKey) -> Answer<Option<Case>> {
        Ok(None)
    }
    fn case_numbered(&self, _: &Party, _: &str) -> Answer<Option<Case>> {
        Ok(None)
    }
    fn case_of_invitation(&self, _: &str) -> Answer<Option<Case>> {
        Ok(None)
    }
    fn cases(&self, _: CaseState, _: DateTime<Utc>) -> Answer<Vec<Case>> {
        Ok(Vec::new())
    }
    fn decision(&self, _: &Target) -> Answer<Option<Decision>> {
        Ok(None)
    }
    fn text_decisions(&self, _: &Party) -> Answer<Vec<Decision>> {
        Ok(Vec::new())
    }
    fn journal(&self, _: usize) -> Answer<Vec<Decision>> {
        Ok(Vec::new())
    }

    // The sender check only reads.
    fn apply(&self, _: &MessageKey, _: DateTime<Utc>, _: &CaseChange) -> Answer<Option<CaseId>> {
        read_only()
    }
    fn set_state(&self, _: CaseId, _: CaseState, _: ClosedBy, _: DateTime<Utc>) -> Answer<()> {
        read_only()
    }
    fn rename(&self, _: CaseId, _: &str) -> Answer<()> {
        read_only()
    }
    fn detach(&self, _: &MessageKey) -> Answer<()> {
        read_only()
    }
    fn decide(&self, _: DateTime<Utc>, _: &NewDecision) -> Answer<DecisionId> {
        read_only()
    }
    fn undo(&self, _: DecisionId, _: DateTime<Utc>) -> Answer<()> {
        read_only()
    }
    fn save_organisation(&self, _: &Organisation) -> Answer<()> {
        read_only()
    }
    fn join_domain(&self, _: &OrganisationId, _: &str) -> Answer<()> {
        read_only()
    }
    fn save_own_object(&self, _: &OwnObject) -> Answer<()> {
        read_only()
    }
    fn remove_own_object(&self, _: &OwnObject) -> Answer<()> {
        read_only()
    }
}
