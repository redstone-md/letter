use std::sync::Mutex;

use chrono::{DateTime, Utc};
use letter_attention::{
    Case, CaseChange, CaseId, CaseState, ClosedBy, Decision, DecisionId, Ledger, MessageKey,
    NewDecision, Organisation, OrganisationId, OwnObject, Party, PortError, Target,
};

/// Cases and decisions in memory, with the promises of the port.
#[derive(Default)]
pub struct Book {
    pub cases: Mutex<Vec<Case>>,
    pub decisions: Mutex<Vec<Decision>>,
    pub organisations: Mutex<Vec<Organisation>>,
    pub objects: Mutex<Vec<OwnObject>>,
    /// Letters that were written in Letter, by the case they answer.
    pub answers: Mutex<Vec<(CaseId, String)>>,
}

impl Book {
    fn find(&self, wanted: impl Fn(&Case) -> bool) -> Option<Case> {
        let cases = self.cases.lock().expect("cases");
        cases.iter().rev().find(|case| wanted(case)).cloned()
    }

    fn change(&self, id: CaseId, change: impl FnOnce(&mut Case)) {
        let mut cases = self.cases.lock().expect("cases");
        let case = cases.iter_mut().find(|case| case.id == id);
        change(case.expect("the case exists"));
    }
}

impl Ledger for Book {
    fn case(&self, id: CaseId) -> Result<Option<Case>, PortError> {
        Ok(self.find(|case| case.id == id))
    }

    fn case_of(&self, message: &MessageKey) -> Result<Option<Case>, PortError> {
        Ok(self.find(|case| case.messages.contains(message)))
    }

    fn case_of_copy(
        &self,
        message: &MessageKey,
        since: DateTime<Utc>,
    ) -> Result<Option<Case>, PortError> {
        let stamp = |key: &MessageKey| {
            let text = key.to_string();
            let stamp = text.split_once('|').map(|(stamp, _)| stamp.to_owned());
            stamp.filter(|stamp| !stamp.starts_with("gm:"))
        };
        let Some(wanted) = stamp(message) else {
            return Ok(None);
        };
        for state in [CaseState::NeedsMe, CaseState::Later, CaseState::Done] {
            let cases = self.cases(state, since)?;
            let has_copy = |case: &Case| {
                let mut members = case.messages.iter();
                members.any(|member| stamp(member).as_ref() == Some(&wanted))
            };
            if let Some(case) = cases.into_iter().find(has_copy) {
                return Ok(Some(case));
            }
        }
        Ok(None)
    }

    fn case_numbered(&self, party: &Party, number: &str) -> Result<Option<Case>, PortError> {
        Ok(self.find(|case| {
            case.content.party == *party && case.content.case_number.as_deref() == Some(number)
        }))
    }

    fn open_about(&self, party: &Party, matter: &str) -> Result<Vec<Case>, PortError> {
        let mut cases = self.cases(CaseState::NeedsMe, DateTime::<Utc>::MAX_UTC)?;
        cases.retain(|case| {
            case.content.party == *party
                && case.content.case_number.is_none()
                && case.content.matter.as_deref() == Some(matter)
        });
        cases.sort_by_key(|case| case.id.0);
        Ok(cases)
    }

    fn case_of_invitation(&self, uid: &str) -> Result<Option<Case>, PortError> {
        Ok(self.find(|case| case.content.invitation.as_deref() == Some(uid)))
    }

    fn is_answered_here(
        &self,
        case: CaseId,
        message_id: Option<&str>,
        _: DateTime<Utc>,
    ) -> Result<bool, PortError> {
        let answers = self.answers.lock().expect("answers");
        Ok(answers
            .iter()
            .any(|(answered, id)| *answered == case && Some(id.as_str()) == message_id))
    }

    fn cases(&self, state: CaseState, since: DateTime<Utc>) -> Result<Vec<Case>, PortError> {
        let cases = self.cases.lock().expect("cases");
        let is_wanted = |case: &&Case| {
            case.state == state && case.closed.is_none_or(|(closed, _)| closed >= since)
        };
        Ok(cases.iter().filter(is_wanted).cloned().collect())
    }

    fn apply(
        &self,
        message: &MessageKey,
        at: DateTime<Utc>,
        change: &CaseChange,
    ) -> Result<Option<CaseId>, PortError> {
        let known = self.case_of(message)?.map(|case| case.id);
        match change {
            CaseChange::None => Ok(known),
            CaseChange::Open(draft) => {
                if let Some(id) = known {
                    self.change(id, |case| case.content = (**draft).clone());
                    return Ok(Some(id));
                }
                let mut cases = self.cases.lock().expect("cases");
                let id = CaseId(i64::try_from(cases.len()).expect("few cases") + 1);
                cases.push(Case {
                    id,
                    content: (**draft).clone(),
                    state: CaseState::NeedsMe,
                    opened_at: at,
                    closed: None,
                    is_said_closed: false,
                    messages: vec![message.clone()],
                    last_news_at: at,
                });
                Ok(Some(id))
            }
            CaseChange::Update { case: id, update } => {
                self.change(*id, |case| {
                    if !case.messages.contains(message) {
                        case.messages.push(message.clone());
                    }
                    case.last_news_at = case.last_news_at.max(at);
                    if update.reopen {
                        (case.state, case.closed) = (CaseState::NeedsMe, None);
                    }
                    if let Some(by) = update.close {
                        (case.state, case.closed) = (CaseState::Done, Some((at, by)));
                    }
                    case.is_said_closed |= update.is_said_closed;
                    if let Some(title) = &update.title {
                        case.content.title.clone_from(title);
                    }
                    if update.due.is_some() {
                        case.content.due.clone_from(&update.due);
                    }
                });
                Ok(Some(*id))
            }
        }
    }

    fn set_state(
        &self,
        id: CaseId,
        state: CaseState,
        by: ClosedBy,
        at: DateTime<Utc>,
    ) -> Result<(), PortError> {
        self.change(id, |case| {
            case.state = state;
            case.closed = (state == CaseState::Done).then_some((at, by));
        });
        Ok(())
    }

    fn rename(&self, id: CaseId, title: &str) -> Result<(), PortError> {
        self.change(id, |case| case.content.title = title.to_owned());
        Ok(())
    }

    fn detach(&self, message: &MessageKey) -> Result<(), PortError> {
        let mut cases = self.cases.lock().expect("cases");
        cases.retain(|case| case.messages != [message.clone()]);
        Ok(())
    }

    fn decide(&self, at: DateTime<Utc>, content: &NewDecision) -> Result<DecisionId, PortError> {
        let mut decisions = self.decisions.lock().expect("decisions");
        let id = DecisionId(i64::try_from(decisions.len()).expect("few decisions") + 1);
        decisions.push(Decision {
            id,
            at,
            content: content.clone(),
            undone_at: None,
        });
        Ok(id)
    }

    fn undo(&self, id: DecisionId, at: DateTime<Utc>) -> Result<(), PortError> {
        let mut decisions = self.decisions.lock().expect("decisions");
        for decision in decisions.iter_mut().filter(|decision| decision.id == id) {
            decision.undone_at = Some(at);
        }
        Ok(())
    }

    fn decision(&self, target: &Target) -> Result<Option<Decision>, PortError> {
        let decisions = self.decisions.lock().expect("decisions");
        let counts = |it: &&Decision| it.undone_at.is_none() && it.content.target == *target;
        Ok(decisions.iter().rev().find(counts).cloned())
    }

    fn text_decisions(&self, _: &Party) -> Result<Vec<Decision>, PortError> {
        let decisions = self.decisions.lock().expect("decisions");
        let counts =
            |it: &&Decision| it.undone_at.is_none() && matches!(it.content.target, Target::Text(_));
        Ok(decisions.iter().filter(counts).cloned().collect())
    }

    fn journal(&self, _: usize) -> Result<Vec<Decision>, PortError> {
        Ok(self.decisions.lock().expect("decisions").clone())
    }

    fn organisation(&self, domain: &str) -> Result<Option<Organisation>, PortError> {
        let organisations = self.organisations.lock().expect("organisations");
        let owns = |it: &&Organisation| it.domains.iter().any(|own| own == domain);
        Ok(organisations.iter().find(owns).cloned())
    }

    fn organisations(&self) -> Result<Vec<Organisation>, PortError> {
        Ok(self.organisations.lock().expect("organisations").clone())
    }

    fn save_organisation(&self, organisation: &Organisation) -> Result<(), PortError> {
        let mut organisations = self.organisations.lock().expect("organisations");
        organisations.push(organisation.clone());
        Ok(())
    }

    fn join_domain(&self, _: &OrganisationId, _: &str) -> Result<(), PortError> {
        Ok(())
    }

    fn own_objects(&self) -> Result<Vec<OwnObject>, PortError> {
        Ok(self.objects.lock().expect("objects").clone())
    }

    fn save_own_object(&self, object: &OwnObject) -> Result<(), PortError> {
        self.objects.lock().expect("objects").push(object.clone());
        Ok(())
    }

    fn remove_own_object(&self, object: &OwnObject) -> Result<(), PortError> {
        self.objects
            .lock()
            .expect("objects")
            .retain(|own| own != object);
        Ok(())
    }
}
