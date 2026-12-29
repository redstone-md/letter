use chrono::{DateTime, Utc};
use letter_core::PortError;

use super::{BrokenPattern, IncidentWatch};
use crate::{
    model::{
        alert::AlertRequest,
        case::{CaseChange, CaseId, CaseState, CaseUpdate, ClosedBy},
        incident::{Broken, Raised},
        reason::{Reason, ReasonValue, Rule},
    },
    ports::{alerts::AlertBook, ledger::Ledger},
};

impl IncidentWatch {
    /// Opens the case of a broken pattern, asks for its alert and notes both. A
    /// stop at any point repeats the rest at the next check and doubles
    /// nothing.
    pub fn tell(
        &self,
        ledger: &dyn Ledger,
        alerts: &dyn AlertBook,
        at: DateTime<Utc>,
        pattern: &BrokenPattern,
    ) -> Result<CaseId, PortError> {
        let (message, content) = (&pattern.message, &pattern.content);
        let case = match ledger.case_of(message)? {
            Some(case) => case.id,
            None => {
                let open = CaseChange::Open(Box::new(content.clone()));
                let opened = ledger.apply(message, at, &open)?;
                opened.ok_or_else(|| PortError::NotFound(format!("the case of {message}")))?
            }
        };
        // The notice had a case of its own, or its copy in another account has
        // one, or the pattern grows. What the user closed or put away before is
        // not what goes wrong now.
        let news = CaseUpdate {
            reopen: true,
            objects: content.objects.clone(),
            reasons: content.reasons.clone(),
            ..CaseUpdate::default()
        };
        let news = CaseChange::Update {
            case,
            update: Box::new(news),
        };
        ledger.apply(message, at, &news)?;
        alerts.request(
            at,
            &AlertRequest {
                case: Some(case),
                ..pattern.alert.clone()
            },
        )?;
        self.incidents.raise(
            at,
            &Raised {
                why: pattern.why,
                incidents: pattern.incidents.clone(),
                case,
            },
        )?;
        // An end that was heard since the check found no case to settle.
        if !matches!(pattern.why, Broken::Flapping { .. }) && !self.is_any_open(case)? {
            self.settle(ledger, at, case)?;
        }
        Ok(case)
    }

    /// Closes a case that `heard` returned. One that also holds a demand stays
    /// open: the end of an attack pays no bill. Returns whether it is closed
    /// now.
    pub fn settle(
        &self,
        ledger: &dyn Ledger,
        at: DateTime<Utc>,
        case: CaseId,
    ) -> Result<bool, PortError> {
        let Some(known) = ledger.case(case)? else {
            return Ok(false);
        };
        if known.state == CaseState::Done {
            return Ok(true);
        }
        // That the text waits for a decision asks for nothing by itself.
        let holds_no_demand = |reason: &Reason| {
            reason.rule == Rule::BrokenPattern
                || matches!(reason.value, ReasonValue::Undecided { .. })
        };
        if known.content.due.is_some() || !known.content.reasons.iter().all(holds_no_demand) {
            return Ok(false);
        }
        ledger.set_state(case, CaseState::Done, ClosedBy::Them, at)?;
        Ok(true)
    }
}
