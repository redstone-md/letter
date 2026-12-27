use std::{collections::HashMap, time::Duration};

use async_imap::{Session, types::Fetch};
use chrono::{DateTime, Utc};
use futures::TryStreamExt;
use letter_accounts::Endpoint;
use secrecy::{ExposeSecret, SecretString};

use super::{
    folders::RemoteFolder,
    transport::{BoxedStream, connect},
    wire::{flags_of, server_message, uid_set},
};
use crate::domain::error::MailError;

/// Bodies are read up to this size. The rest stays on the server
/// until somebody opens the message.
const MAX_BODY_BYTES: u32 = 512 * 1024;

/// Servers drop idle clients after 30 minutes (RFC 2177).
const IDLE_LIMIT: Duration = Duration::from_secs(25 * 60);

#[derive(Debug)]
pub(crate) struct RemoteMessage {
    pub uid: u32,
    pub seen: bool,
    pub flagged: bool,
    pub received_at: DateTime<Utc>,
    pub raw: Vec<u8>,
    /// The message is larger than `raw`.
    pub is_partial: bool,
}

/// The state of a folder right after it was selected.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Selection {
    pub uid_validity: u32,
    pub message_count: u32,
}

/// An authenticated IMAP session.
#[derive(Debug)]
pub struct ImapConnection {
    session: Session<BoxedStream>,
}

impl ImapConnection {
    pub async fn open(endpoint: &Endpoint, password: &SecretString) -> Result<Self, MailError> {
        let client = connect(endpoint).await?;
        let session = client
            .login(&endpoint.username, password.expose_secret())
            .await
            .map_err(|(error, _)| match error {
                async_imap::error::Error::No(reason) | async_imap::error::Error::Bad(reason) => {
                    MailError::Authentication(server_message(&reason))
                }
                other => MailError::Imap(other),
            })?;
        Ok(Self { session })
    }

    pub(crate) async fn folders(&mut self) -> Result<Vec<RemoteFolder>, MailError> {
        let names = self
            .session
            .list(Some(""), Some("*"))
            .await?
            .try_collect::<Vec<_>>()
            .await?;
        Ok(names
            .iter()
            .filter_map(RemoteFolder::from_listing)
            .collect())
    }

    pub(crate) async fn select(&mut self, folder: &str) -> Result<Selection, MailError> {
        let mailbox = self.session.select(folder).await?;
        Ok(Selection {
            uid_validity: mailbox.uid_validity.unwrap_or_default(),
            message_count: mailbox.exists,
        })
    }

    /// UIDs of the newest `limit` messages in the selected folder.
    pub(crate) async fn newest_uids(
        &mut self,
        message_count: u32,
        limit: u32,
    ) -> Result<Vec<u32>, MailError> {
        if message_count == 0 {
            return Ok(Vec::new());
        }
        let first = message_count.saturating_sub(limit) + 1;
        let fetched: Vec<Fetch> = self
            .session
            .fetch(format!("{first}:*"), "(UID)")
            .await?
            .try_collect()
            .await?;
        Ok(fetched.iter().filter_map(|message| message.uid).collect())
    }

    pub(crate) async fn uids_after(&mut self, uid: u32) -> Result<Vec<u32>, MailError> {
        let found = self
            .session
            .uid_search(format!("UID {}:*", uid.saturating_add(1)))
            .await?;
        // "N:*" always matches the last message, even when its UID is below N.
        let mut uids: Vec<u32> = found.into_iter().filter(|found| *found > uid).collect();
        uids.sort_unstable();
        Ok(uids)
    }

    pub(crate) async fn fetch(&mut self, uids: &[u32]) -> Result<Vec<RemoteMessage>, MailError> {
        let query = format!("(UID FLAGS INTERNALDATE BODY.PEEK[]<0.{MAX_BODY_BYTES}>)");
        let fetched: Vec<Fetch> = self
            .session
            .uid_fetch(uid_set(uids), query)
            .await?
            .try_collect()
            .await?;
        Ok(fetched
            .iter()
            .filter_map(|message| {
                let (seen, flagged) = flags_of(message);
                let raw = message.body()?.to_vec();
                Some(RemoteMessage {
                    uid: message.uid?,
                    seen,
                    flagged,
                    received_at: message
                        .internal_date()
                        .map_or_else(Utc::now, |date| date.with_timezone(&Utc)),
                    is_partial: raw.len() >= MAX_BODY_BYTES as usize,
                    raw,
                })
            })
            .collect())
    }

    /// The whole source of a message in the selected folder.
    pub(crate) async fn source(&mut self, uid: u32) -> Result<Option<Vec<u8>>, MailError> {
        let fetched: Vec<Fetch> = self
            .session
            .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
            .await?
            .try_collect()
            .await?;
        Ok(fetched
            .iter()
            .find(|message| message.uid == Some(uid))
            .and_then(|message| Some(message.body()?.to_vec())))
    }

    /// Finds a message by its Message-ID in the selected folder.
    pub(crate) async fn find(&mut self, rfc_id: &str) -> Result<Option<u32>, MailError> {
        // The id comes from the sender and must not become a command.
        if rfc_id.contains(|letter: char| letter.is_control() || "\"\\".contains(letter)) {
            return Ok(None);
        }
        let found = self
            .session
            .uid_search(format!("HEADER Message-ID \"{rfc_id}\""))
            .await?;
        Ok(found.into_iter().max())
    }

    /// Seen and flagged state by UID. UIDs that no longer exist are absent.
    pub(crate) async fn flags(
        &mut self,
        uids: &[u32],
    ) -> Result<HashMap<u32, (bool, bool)>, MailError> {
        let fetched: Vec<Fetch> = self
            .session
            .uid_fetch(uid_set(uids), "(UID FLAGS)")
            .await?
            .try_collect()
            .await?;
        Ok(fetched
            .iter()
            .filter_map(|message| Some((message.uid?, flags_of(message))))
            .collect())
    }

    pub(crate) async fn set_flag(
        &mut self,
        uids: &[u32],
        flag: &str,
        enabled: bool,
    ) -> Result<(), MailError> {
        let sign = if enabled { '+' } else { '-' };
        self.session
            .uid_store(uid_set(uids), format!("{sign}FLAGS.SILENT ({flag})"))
            .await?
            .try_collect::<Vec<_>>()
            .await?;
        Ok(())
    }

    pub(crate) async fn create_folder(&mut self, name: &str) -> Result<(), MailError> {
        self.session.create(name).await?;
        Ok(self.session.subscribe(name).await?)
    }

    /// Moves a message out of the selected folder.
    pub(crate) async fn move_to(&mut self, uid: u32, target: &str) -> Result<(), MailError> {
        let capabilities = self.session.capabilities().await?;
        if capabilities.has_str("MOVE") {
            self.session.uid_mv(uid.to_string(), target).await?;
            return Ok(());
        }
        self.session.uid_copy(uid.to_string(), target).await?;
        self.set_flag(&[uid], "\\Deleted", true).await?;
        // A plain EXPUNGE would also erase messages other clients marked.
        if capabilities.has_str("UIDPLUS") {
            self.session
                .uid_expunge(uid.to_string())
                .await?
                .try_collect::<Vec<_>>()
                .await?;
        }
        Ok(())
    }

    pub(crate) async fn append_seen(&mut self, folder: &str, raw: &[u8]) -> Result<(), MailError> {
        Ok(self
            .session
            .append(folder, Some("(\\Seen)"), None, raw)
            .await?)
    }

    /// Opens a connection that watches the inbox. Open it before a
    /// synchronisation: the server then reports whatever arrives meanwhile.
    pub async fn watch_inbox(
        endpoint: &Endpoint,
        password: &SecretString,
    ) -> Result<Self, MailError> {
        let mut connection = Self::open(endpoint, password).await?;
        connection.session.select("INBOX").await?;
        Ok(connection)
    }

    /// Waits until the watched inbox changes or the idle limit passes, then
    /// closes the connection.
    pub async fn wait_for_mail(self) -> Result<(), MailError> {
        let mut idle = self.session.idle();
        idle.init().await?;
        let (response, _stop) = idle.wait_with_timeout(IDLE_LIMIT);
        response.await?;
        Self {
            session: idle.done().await?,
        }
        .close()
        .await;
        Ok(())
    }

    pub async fn close(mut self) {
        // The work is already done; a failed goodbye changes nothing.
        if let Err(error) = self.session.logout().await {
            tracing::debug!(%error, "logout failed");
        }
    }
}
