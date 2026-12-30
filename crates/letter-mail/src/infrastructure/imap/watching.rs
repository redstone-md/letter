//! Waiting for new mail with `IDLE` (RFC 2177).

use async_imap::extensions::idle::IdleResponse;
use letter_accounts::{Credential, Endpoint};
use tokio::time::timeout;

use super::{
    connection::{ImapConnection, is_news},
    folders::INBOX,
};
use crate::domain::error::MailError;

/// How a wait for mail ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sight {
    /// Something in the folder changed.
    Changed,
    /// Nothing did within the time limit.
    Quiet,
    /// The caller had something else to do.
    Interrupted,
}

impl ImapConnection {
    /// Opens a connection that watches the inbox. Open it before a
    /// synchronisation: the server then reports whatever arrives meanwhile.
    pub async fn watch_inbox(
        endpoint: &Endpoint,
        credential: &Credential,
    ) -> Result<Self, MailError> {
        let mut connection = Self::open(endpoint, credential).await?;
        connection.enter(INBOX).await?;
        Ok(connection)
    }

    /// Waits until the watched inbox changes or the time limit passes, then
    /// closes the connection.
    pub async fn wait_for_mail(self) -> Result<(), MailError> {
        let (connection, _) = self.watch(std::future::pending()).await?;
        connection.close().await;
        Ok(())
    }

    /// Without it, only asking again finds new mail.
    pub(crate) fn can_watch(&self) -> bool {
        self.abilities.idle
    }

    /// Waits in the folder that is open for reading. When the connection comes
    /// back, the server has proven that it still answers. A caller that drops
    /// the wait loses the connection; `interrupt` ends it properly.
    pub(crate) async fn watch(
        mut self,
        interrupt: impl Future<Output = ()>,
    ) -> Result<(Self, Sight), MailError> {
        if self.take_news() {
            return Ok((self, Sight::Changed));
        }
        let Self {
            session,
            line,
            patience,
            abilities,
            host,
            entered,
            search_charset,
            ..
        } = self;
        let heard = session.unsolicited_responses.clone();
        let mut idle = session.idle();
        idle.init().await?;
        // A server may report what it has held back before the wait begins.
        let has_news = std::iter::from_fn(|| heard.try_recv().ok())
            .fold(false, |found, response| found | is_news(&response));
        line.set_watching(true);
        let sight = if has_news {
            Ok(Sight::Changed)
        } else {
            let (change, _stop) = idle.wait_with_timeout(patience.watch);
            // Some servers send a sign of life every two minutes. The outer
            // limit keeps them from postponing the check for ever.
            tokio::select! {
                () = interrupt => Ok(Sight::Interrupted),
                ended = timeout(patience.watch, change) => match ended {
                    Err(_) => Ok(Sight::Quiet),
                    Ok(Ok(IdleResponse::NewData(_))) => Ok(Sight::Changed),
                    Ok(Ok(_)) => Ok(Sight::Quiet),
                    Ok(Err(error)) => Err(error),
                },
            }
        };
        line.set_watching(false);
        let sight = sight?;
        // The answer to DONE is the proof that the server is still there.
        let session = timeout(patience.command, idle.done())
            .await
            .map_err(|_| MailError::Timeout { host: host.clone() })??;
        Ok((
            Self {
                session,
                line,
                patience,
                abilities,
                host,
                entered,
                search_charset,
                has_news: false,
            },
            sight,
        ))
    }
}
