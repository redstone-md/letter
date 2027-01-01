//! What a judged message changes about the cases.

use chrono::{DateTime, Utc};
use letter_attention::{CaseChange, CaseId, Evidence, Ledger, Placement, PortError};

use super::TriageIntake;

impl TriageIntake {
    /// Carries out what the message does to the cases. Other messages of a
    /// case that moved stand somewhere else from now on. `withdrawn` is the case
    /// that was taken back before the message was judged again.
    pub(super) fn change_cases(
        &self,
        evidence: &Evidence,
        placement: &Placement,
        withdrawn: Option<CaseId>,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let key = &evidence.key;
        let at = evidence.arrival.at.or(evidence.content.written_at);
        let before = match &placement.case {
            CaseChange::Update { case, .. } => self.work.case(*case)?,
            CaseChange::Open(_) | CaseChange::None => self.work.case_of(key)?,
        };
        let at = at.unwrap_or(now);
        let changed = match withdrawn {
            Some(case) => self.work.open_as(case, key, at, &placement.case)?,
            None => self.work.apply(key, at, &placement.case)?,
        };
        let Some(id) = changed else {
            return Ok(());
        };
        let Some(case) = self.work.case(id)? else {
            return Ok(());
        };
        self.comeback.case_moved(&case, now)?;
        if before.is_some_and(|before| before.state != case.state) {
            let others = case.messages.into_iter().filter(|other| other != key);
            self.affected.add(others);
        }
        Ok(())
    }
}
