//! Finding and removing versions of a draft in the folder that is open for
//! changes.

use super::connection::ImapConnection;
use crate::{
    domain::{error::MailError, message::ReadStage, stored_draft::ServerCopy},
    infrastructure::{composing::version_digest, parsing::MimeParser},
};

impl ImapConnection {
    /// Whether an old version can be removed without touching what other
    /// programs marked as deleted.
    pub(crate) fn can_replace_drafts(&self) -> bool {
        self.abilities.uidplus
    }

    /// The UID of exactly this version. `None` when it is gone, also when
    /// another program saved its own version under the same Message-ID.
    pub(crate) async fn find_version(
        &mut self,
        copy: &ServerCopy,
        uid_validity: u32,
    ) -> Result<Option<u32>, MailError> {
        // A message never changes under its UID, so the number is proof enough.
        if let Some((validity, uid)) = copy.place
            && validity == uid_validity
        {
            let is_there = self.flags_of(&[uid]).await?.contains_key(&uid);
            return Ok(is_there.then_some(uid));
        }
        let Some(uid) = self.find(&copy.rfc_id).await? else {
            return Ok(None);
        };
        let source = self.source(uid).await?;
        let is_same = source.is_some_and(|raw| version_digest(&raw) == copy.digest);
        Ok(is_same.then_some(uid))
    }

    /// Whether the message under this number is this version. The place alone
    /// may come from a list that somebody else wrote.
    ///
    /// Some servers write a message anew when they take it, so its bytes need
    /// not be those of the upload. The Message-ID, which is made for each version,
    /// is enough where the bytes differ.
    pub(crate) async fn is_version(
        &mut self,
        copy: &ServerCopy,
        uid: u32,
    ) -> Result<bool, MailError> {
        let Some(raw) = self.source(uid).await? else {
            return Ok(false);
        };
        let message = MimeParser.parse(&raw, None, ReadStage::Complete);
        Ok(version_digest(&raw) == copy.digest
            || message.is_some_and(|message| message.rfc_id == copy.rfc_id))
    }

    /// Takes one version off the server, and nothing else.
    pub(crate) async fn remove_version(
        &mut self,
        uid: u32,
        trash: Option<&str>,
    ) -> Result<(), MailError> {
        // Gmail keeps in All Mail what is only expunged from another folder.
        // Without `UIDPLUS`, an expunged folder would lose the messages that
        // other programs marked as well.
        if (self.abilities.gmail || !self.abilities.uidplus)
            && let Some(trash) = trash
        {
            let moved = self.move_to(uid, trash).await;
            return moved.map_err(|error| self.plain(error));
        }
        self.set_flag(&[uid], "\\Deleted", true).await?;
        if self.abilities.uidplus {
            self.exchange(&format!("UID EXPUNGE {uid}"), |_| {}).await?;
        }
        Ok(())
    }

    /// `create_folder` for a server that may not want it.
    pub(crate) async fn create_drafts_folder(&mut self, name: &str) -> Result<(), MailError> {
        let created = self.create_folder(name).await;
        created.map_err(|error| self.plain(error))
    }

    /// The library's own commands report a refusal like a broken connection,
    /// which would end the round and every later one.
    fn plain(&self, error: MailError) -> MailError {
        match error {
            MailError::Imap(error) => self.refused(error),
            other => other,
        }
    }
}
