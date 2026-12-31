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

    /// Keeps the results with the messages, until another reading of one from
    /// the server replaces its content. One that is gone is left out.
    pub fn save_signatures(
        &self,
        found: &[(MessageId, &[SignatureCheck])],
    ) -> Result<(), MailError> {
        if found.is_empty() {
            return Ok(());
        }
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        for (id, checks) in found {
            let json = serde_json::to_string(checks)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
            transaction
                .prepare_cached(
                    "UPDATE contents SET signatures = ?2
                     WHERE message = ?1 AND signatures IS NOT ?2",
                )?
                .execute(params![id.0, json])?;
        }
        transaction.commit()?;
        Ok(())
    }
}
