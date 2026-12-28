use std::sync::Mutex;

use chrono::{DateTime, Utc};
use letter_attention::{Alert, AlertBook, AlertId, AlertRequest, CaseId, Party, PortError};

/// Only what was asked for, each mark once. Showing alerts is tested with the
/// real store.
#[derive(Default)]
pub struct Requests(pub Mutex<Vec<AlertRequest>>);

impl AlertBook for Requests {
    fn request(&self, _: DateTime<Utc>, request: &AlertRequest) -> Result<AlertId, PortError> {
        let mut known = self.0.lock().expect("requests");
        let at = known.iter().position(|it| it.mark == request.mark);
        let at = at.unwrap_or_else(|| {
            known.push(request.clone());
            known.len() - 1
        });
        Ok(AlertId(i64::try_from(at).expect("few alerts")))
    }

    fn due(&self) -> Result<Vec<Alert>, PortError> {
        Ok(Vec::new())
    }

    fn unanswered(&self) -> Result<Vec<Alert>, PortError> {
        Ok(Vec::new())
    }

    fn unconfirmed_since(&self, _: &Party, _: DateTime<Utc>) -> Result<Vec<Alert>, PortError> {
        Ok(Vec::new())
    }

    fn of_case(&self, _: CaseId) -> Result<Vec<Alert>, PortError> {
        Ok(Vec::new())
    }

    fn posted(&self, _: AlertId, _: DateTime<Utc>) -> Result<(), PortError> {
        Ok(())
    }

    fn opened(&self, _: AlertId) -> Result<(), PortError> {
        Ok(())
    }

    fn dropped(&self, _: AlertId) -> Result<(), PortError> {
        Ok(())
    }
}
