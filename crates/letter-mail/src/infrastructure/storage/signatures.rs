use letter_core::SignatureCheck;
use rusqlite::{OptionalExtension, params, types::Type};

use super::MailStore;
use crate::domain::{error::MailError, message::MessageId};

impl MailStore {
    /// What the check on this computer found out about this copy. Another copy
    /// does not answer for it: somebody can send a message with the names of a
    /// genuine one, and that would make it genuine too.
    pub(super) fn signatures(
        &self,
        id: MessageId,
    ) -> Result<Option<Vec<SignatureCheck>>, MailError> {
        let kept = self
            .reader()
            .prepare_cached("SELECT signatures FROM contents WHERE message = ?1")?
            .query_row([id.0], |row| {
                let Some(json) = row.get::<_, Option<String>>(0)? else {
                    return Ok(None);
                };
                serde_json::from_str(&json).map(Some).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(0, Type::Text, error.into())
                })
            })
            .optional()?;
        Ok(kept.flatten())
    }

    /// Keeps the results with the message, until another reading of it from
    /// the server replaces its content.
    pub fn save_signatures(
        &self,
        id: MessageId,
        checks: &[SignatureCheck],
    ) -> Result<(), MailError> {
        let json = serde_json::to_string(checks)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
        let changed = self
            .writer()
            .prepare_cached("UPDATE contents SET signatures = ?2 WHERE message = ?1")?
            .execute(params![id.0, json])?;
        if changed == 0 {
            return Err(MailError::MessageNotFound(id.0));
        }
        Ok(())
    }
}
