use std::sync::Arc;

use letter_accounts::{Account, Credential, Credentials};

use crate::{
    domain::{error::MailError, health::FailureKind},
    infrastructure::imap::{ImapConnection, Patience},
};

/// Opens connections of one account.
pub(super) struct Connections {
    pub account: Account,
    pub credentials: Arc<Credentials>,
    pub patience: Patience,
}

impl Connections {
    pub async fn open(&self) -> Result<ImapConnection, MailError> {
        match self.log_in().await {
            // A token may be withdrawn before its time, which some servers
            // call a temporary failure; a new one is cheap. A refused password
            // is never tried again.
            Err((
                Some(Credential::AccessToken(_)),
                MailError::Authentication(_)
                | MailError::Busy {
                    kind: FailureKind::Other,
                    ..
                },
            )) => {
                self.credentials.forget_token(&self.account.id);
                self.log_in().await.map_err(|(_, error)| error)
            }
            opened => opened.map_err(|(_, error)| error),
        }
    }

    async fn log_in(&self) -> Result<ImapConnection, (Option<Credential>, MailError)> {
        let credential = self
            .credentials
            .of(&self.account)
            .await
            .map_err(|error| (None, error.into()))?;
        ImapConnection::open_with(&self.account.imap, &credential, self.patience)
            .await
            .map_err(|error| (Some(credential), error))
    }
}
