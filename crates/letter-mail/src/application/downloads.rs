use std::sync::Arc;

use letter_accounts::{Account, Credential};

use super::{locating::locate, off_thread::with_store, sync::faults::is_local};
use crate::{
    domain::{
        error::MailError,
        message::{Message, MessageId, ReadStage},
    },
    infrastructure::{
        imap::{ImapConnection, Patience, Received},
        parsing::MimeParser,
        storage::{MailStore, Whole},
    },
};

/// Brings complete messages from the server when somebody needs them.
pub struct Downloads {
    store: Arc<MailStore>,
    patience: Patience,
}

impl Downloads {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self::with_patience(store, Patience::default())
    }

    /// There is no limit for a whole download: a large message on a slow line
    /// may take long, as long as it moves.
    pub fn with_patience(store: Arc<MailStore>, patience: Patience) -> Self {
        Self { store, patience }
    }

    /// The complete source of a message, from the store or from the server. A
    /// message known only in part is completed in the store as well.
    pub async fn source(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
    ) -> Result<Vec<u8>, MailError> {
        let nobody = Received::default();
        self.source_counted(account, credential, id, &nobody).await
    }

    /// The same for somebody who watches how much of it has come.
    pub async fn source_counted(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
        received: &Received,
    ) -> Result<Vec<u8>, MailError> {
        if let Some(raw) = with_store(&self.store, move |store| store.source(id)).await? {
            return Ok(raw);
        }
        let mut connection = self.open(account, credential).await?;
        connection.tell(received);
        let fetched = self.fetch(&mut connection, id).await;
        connection.close().await;
        let mut kept = self.keep(vec![fetched?]).await?;
        kept.pop().ok_or(MailError::NotOnServer)
    }

    /// Brings the sources of many messages of one account into the store over
    /// one connection. `failed` gets each that did not come, and why. Only an
    /// error that ended the connection stops the rest; what came before it is
    /// kept.
    pub async fn keep_sources(
        &self,
        account: &Account,
        credential: &Credential,
        ids: &[MessageId],
        mut failed: impl FnMut(MessageId, MailError),
    ) -> Result<(), MailError> {
        let asked = ids.to_vec();
        let missing = with_store(&self.store, move |store| {
            let mut missing = Vec::new();
            for id in asked {
                if store.kept_source(id)?.is_none() {
                    missing.push(id);
                }
            }
            Ok(missing)
        })
        .await?;
        if missing.is_empty() {
            return Ok(());
        }
        let mut connection = self.open(account, credential).await?;
        let mut fetched = Vec::new();
        let mut size = 0;
        let mut ended = Ok(());
        for id in missing {
            match self.fetch(&mut connection, id).await {
                Ok(source) => {
                    size += source.raw.len();
                    fetched.push(source);
                }
                Err(error) if is_local(&error) => failed(id, error),
                Err(error) => {
                    ended = Err(error);
                    break;
                }
            }
            if fetched.len() >= TOGETHER || size >= MOST_BYTES {
                size = 0;
                self.keep(std::mem::take(&mut fetched)).await?;
            }
        }
        self.keep(fetched).await?;
        if ended.is_ok() {
            connection.close().await;
        }
        ended
    }

    async fn open(
        &self,
        account: &Account,
        credential: &Credential,
    ) -> Result<ImapConnection, MailError> {
        ImapConnection::open_with(&account.imap, credential, self.patience).await
    }

    /// Reads a message from the server.
    async fn fetch(
        &self,
        connection: &mut ImapConnection,
        id: MessageId,
    ) -> Result<Fetched, MailError> {
        let message = self.store.message(id)?;
        let folder = self
            .store
            .folder(message.folder)?
            .ok_or(MailError::MessageNotFound(id.0))?;
        // Under a new validity the UID belongs to another message.
        let validity = connection.stay_in(&folder.remote_name).await?;
        with_store(&self.store, move |store| {
            store.renew_uid_validity(folder.id, validity)
        })
        .await?;
        let uid = locate(&self.store, connection, &message).await?;
        let raw = match uid {
            Some(uid) => connection.source(uid).await?,
            None => None,
        };
        Ok(Fetched {
            raw: raw.ok_or(MailError::NotOnServer)?,
            message,
        })
    }

    /// Stores them in one go and returns the sources.
    async fn keep(&self, fetched: Vec<Fetched>) -> Result<Vec<Vec<u8>>, MailError> {
        if fetched.is_empty() {
            return Ok(Vec::new());
        }
        with_store(&self.store, move |store| {
            let whole: Vec<_> = fetched.iter().map(Fetched::parsed).collect();
            store.complete_all(&whole)?;
            drop(whole);
            Ok(fetched.into_iter().map(|one| one.raw).collect())
        })
        .await
    }
}

/// Sources that are stored at once, by number and by bytes.
const TOGETHER: usize = 25;
const MOST_BYTES: usize = 8 * 1024 * 1024;

/// A source that is not in the store yet.
struct Fetched {
    message: Message,
    raw: Vec<u8>,
}

impl Fetched {
    fn parsed(&self) -> Whole<'_> {
        let known = &self.message;
        // The text of others is here already.
        let is_partial = known.state.is_partial();
        let parse = || MimeParser.parse(&self.raw, known.arrival.at, ReadStage::Complete);
        Whole {
            id: known.id,
            message: is_partial.then(parse).flatten(),
            raw: &self.raw,
        }
    }
}
