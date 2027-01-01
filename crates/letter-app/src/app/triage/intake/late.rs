//! Alerts about mail that is not new.

use chrono::{DateTime, Utc};
use letter_attention::{AlertBook, AlertRequest, AlertSort, Case, CaseState, PortError};

use super::TriageIntake;

impl TriageIntake {
    /// Mail that is not new asks for attention only when it belongs to an open
    /// case of which nobody has heard yet, and calls at once only while its
    /// date lies ahead.
    pub(super) fn late_alert(
        &self,
        mut request: AlertRequest,
        case: Option<&Case>,
        now: DateTime<Utc>,
    ) -> Result<Option<AlertRequest>, PortError> {
        let Some(case) = case.filter(|case| case.state == CaseState::NeedsMe) else {
            return Ok(None);
        };
        if !self.work.of_case(case.id)?.is_empty() {
            return Ok(None);
        }
        let due = case.content.due.as_ref().and_then(|due| due.at);
        if due.is_none_or(|due| due <= now) {
            request.sort = AlertSort::Digest;
        }
        Ok(Some(request))
    }
}
