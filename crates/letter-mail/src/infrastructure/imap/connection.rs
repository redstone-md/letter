use std::time::Duration;

use async_imap::{
    Session,
    error::Error,
    imap_proto::{MailboxDatum, Response},
    types::{Capabilities, UnsolicitedResponse},
};
use futures::TryStreamExt;
use letter_accounts::{Credential, Endpoint};

use super::{
    folders::RemoteFolder,
    login::login,
    patience::{Line, Patience},
    transport::{BoxedStream, connect},
    wire::{Refusal, end_of},
};
use crate::domain::error::MailError;

/// The state of a folder at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FolderStatus {
    pub uid_validity: u32,
    pub message_count: u32,
    /// Every later message gets this UID or a higher one.
    pub uid_next: Option<u32>,
    /// `None` on servers without `CONDSTORE`.
    pub modseq: Option<u64>,
    /// Known only when the folder was asked about, not when it was opened.
    pub unseen: Option<u32>,
}

/// What the server can do beyond the basic protocol.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Abilities {
    pub idle: bool,
    pub condstore: bool,
    pub gmail: bool,
    pub moves: bool,
    pub uidplus: bool,
}

impl Abilities {
    fn of(capabilities: &Capabilities) -> Self {
        let has = |name| capabilities.has_str(name);
        Self {
            idle: has("IDLE"),
            condstore: has("CONDSTORE") || has("QRESYNC"),
            gmail: has("X-GM-EXT-1"),
            moves: has("MOVE"),
            uidplus: has("UIDPLUS"),
        }
    }
}

/// An authenticated IMAP session.
///
/// Its methods are grouped by concern in the sibling modules: `reading`,
/// `changes` and `watching`.
#[derive(Debug)]
pub struct ImapConnection {
    pub(super) session: Session<BoxedStream>,
    pub(super) line: Line,
    pub(super) patience: Patience,
    pub(super) abilities: Abilities,
    pub(super) host: String,
    /// The folder that is open for reading, with its UIDVALIDITY.
    pub(super) entered: Option<(String, u32)>,
    /// The server mentioned a change of that folder in passing.
    pub(super) has_news: bool,
}

impl ImapConnection {
    pub async fn open(endpoint: &Endpoint, credential: &Credential) -> Result<Self, MailError> {
        Self::open_with(endpoint, credential, Patience::default()).await
    }

    /// Opens a connection with other time limits than the usual ones.
    pub async fn open_with(
        endpoint: &Endpoint,
        credential: &Credential,
        patience: Patience,
    ) -> Result<Self, MailError> {
        let host = endpoint.host.clone();
        let line = Line::default();
        let client = connect(endpoint, &patience, &line).await?;
        let session = async {
            let mut session = login(client, endpoint, credential).await?;
            let capabilities = session.capabilities().await?;
            // No server is without any. The library says so when the
            // connection ends before the answer.
            if capabilities.is_empty() {
                return Err(Error::ConnectionLost.into());
            }
            Ok((session, Abilities::of(&capabilities)))
        };
        let (session, abilities) = within(patience.command, &host, session).await?;
        Ok(Self {
            session,
            line,
            patience,
            abilities,
            host,
            entered: None,
            has_news: false,
        })
    }

    pub(crate) async fn folders(&mut self) -> Result<Vec<RemoteFolder>, MailError> {
        let names: Vec<_> = self
            .session
            .list(Some(""), Some("*"))
            .await?
            .try_collect()
            .await?;
        // Every account has an inbox, so an empty list is a lost connection.
        if names.is_empty() {
            return Err(Error::ConnectionLost.into());
        }
        Ok(RemoteFolder::all_of(&names, self.abilities.gmail))
    }

    /// Asks about a folder without opening it. `None` when the answer cannot
    /// be used; the folder has to be opened then.
    pub(crate) async fn status(&mut self, folder: &str) -> Result<Option<FolderStatus>, MailError> {
        let items = if self.abilities.condstore {
            "(MESSAGES UIDNEXT UIDVALIDITY UNSEEN HIGHESTMODSEQ)"
        } else {
            "(MESSAGES UIDNEXT UIDVALIDITY UNSEEN)"
        };
        let asked = self.session.status(folder, items).await;
        let mailbox = asked.map_err(|error| self.refused(error))?;
        // The library returns zeros when it does not recognise the name.
        Ok(mailbox.uid_validity.map(|uid_validity| FolderStatus {
            uid_validity,
            message_count: mailbox.exists,
            uid_next: mailbox.uid_next,
            modseq: mailbox.highest_modseq,
            unseen: mailbox.unseen,
        }))
    }

    /// Opens a folder for reading. Nothing on the server changes by it.
    pub(crate) async fn enter(&mut self, folder: &str) -> Result<FolderStatus, MailError> {
        self.entered = None;
        let host = self.host.clone();
        let opening = async { Ok(self.session.examine(folder).await) };
        let opened = within(self.patience.command, &host, opening).await?;
        let mailbox = opened.map_err(|error| self.refused(error))?;
        // UIDs mean nothing without their validity, and the library returns an
        // empty folder when the connection ends in the middle.
        let uid_validity = mailbox.uid_validity.ok_or(Error::ConnectionLost)?;
        self.take_news();
        // Some servers give the validity before the number of messages. Only a
        // living connection proves that the folder is empty: everything here
        // would be deleted otherwise.
        if mailbox.exists == 0 || mailbox.uid_next.is_none() {
            self.check().await?;
        }
        self.entered = Some((folder.to_owned(), uid_validity));
        Ok(FolderStatus {
            uid_validity,
            message_count: mailbox.exists,
            uid_next: mailbox.uid_next,
            modseq: mailbox.highest_modseq,
            unseen: None,
        })
    }

    /// Opens a folder for reading, unless it is open already. Returns its
    /// UIDVALIDITY.
    pub(crate) async fn stay_in(&mut self, folder: &str) -> Result<u32, MailError> {
        match &self.entered {
            Some((name, uid_validity)) if name == folder => Ok(*uid_validity),
            _ => Ok(self.enter(folder).await?.uid_validity),
        }
    }

    /// Whether one folder holds all mail and the others are only labels on it.
    pub(crate) fn has_labels(&self) -> bool {
        self.abilities.gmail
    }

    pub(crate) fn is_in(&self, folder: &str) -> bool {
        matches!(&self.entered, Some((name, _)) if name == folder)
    }

    /// Whether the open folder changed since the last call. Servers report new
    /// mail along with the answer to any command, and only once.
    pub(super) fn take_news(&mut self) -> bool {
        while let Ok(response) = self.session.unsolicited_responses.try_recv() {
            self.has_news |= is_news(&response);
        }
        std::mem::take(&mut self.has_news)
    }

    /// Opens a folder for changes. Returns its UIDVALIDITY, if the server says it.
    pub(crate) async fn select(&mut self, folder: &str) -> Result<Option<u32>, MailError> {
        self.entered = None;
        let host = self.host.clone();
        let opening = async { Ok(self.session.select(folder).await) };
        let opened = within(self.patience.command, &host, opening).await?;
        let uid_validity = opened.map_err(|error| self.refused(error))?.uid_validity;
        // The library takes a connection that ends in the middle for an answer.
        // Whoever changes mail would take all of it for gone.
        self.check().await?;
        Ok(uid_validity)
    }

    /// Whether the server still answers.
    pub(crate) async fn check(&mut self) -> Result<(), MailError> {
        let limit = self.patience.command;
        let host = self.host.clone();
        within(limit, &host, self.exchange("NOOP", |_| {})).await
    }

    /// Bytes received since the last call.
    pub(crate) fn take_traffic(&self) -> u64 {
        self.line.take_received()
    }

    pub async fn close(mut self) {
        // The work is already done; a failed goodbye changes nothing.
        let goodbye = tokio::time::timeout(self.patience.command, self.session.logout());
        match goodbye.await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::debug!(%error, "logout failed"),
            Err(_) => tracing::debug!("logout was not answered"),
        }
    }

    /// Runs a command, hands every answer to `take`, the last one included, and
    /// returns its result.
    ///
    /// The library's own methods for reading and marking messages ignore a
    /// refusal and a connection that ends in the middle. Mail would be missing
    /// without an error.
    pub(super) async fn exchange(
        &mut self,
        command: &str,
        mut take: impl FnMut(&Response<'_>),
    ) -> Result<(), MailError> {
        let tag = self.session.run_command(command).await?;
        loop {
            let response = self
                .session
                .read_response()
                .await
                .map_err(|error| self.fault(error))?
                .ok_or(Error::ConnectionLost)?;
            self.has_news |= matches!(
                response.parsed(),
                Response::MailboxData(MailboxDatum::Exists(_)) | Response::Expunge(_)
            );
            take(response.parsed());
            if let Some(result) = end_of(response.parsed(), &tag) {
                return result;
            }
        }
    }

    pub(super) fn refused(&self, error: Error) -> MailError {
        match error {
            Error::No(reason) | Error::Bad(reason) => Refusal::from_library(&reason).of_command(),
            Error::Io(error) => self.fault(error),
            other => other.into(),
        }
    }

    pub(super) fn fault(&self, error: std::io::Error) -> MailError {
        if error.kind() == std::io::ErrorKind::TimedOut {
            return MailError::Timeout {
                host: self.host.clone(),
            };
        }
        Error::Io(error).into()
    }
}

/// Whether an answer that nobody asked for says that a folder changed.
pub(super) fn is_news(response: &UnsolicitedResponse) -> bool {
    use UnsolicitedResponse::{Exists, Expunge};
    matches!(response, Exists(_) | Expunge(_))
}

/// Ends work that takes longer than `limit`, although bytes may still come.
async fn within<T>(
    limit: Duration,
    host: &str,
    work: impl Future<Output = Result<T, MailError>>,
) -> Result<T, MailError> {
    tokio::time::timeout(limit, work).await.unwrap_or_else(|_| {
        Err(MailError::Timeout {
            host: host.to_owned(),
        })
    })
}
