//! Moves, flags and new folders on the server.

use super::{connection::ImapConnection, ranges::uid_set};
use crate::domain::error::MailError;

impl ImapConnection {
    pub(crate) async fn set_flag(
        &mut self,
        uids: &[u32],
        flag: &str,
        enabled: bool,
    ) -> Result<(), MailError> {
        let sign = if enabled { '+' } else { '-' };
        let command = format!("UID STORE {} {sign}FLAGS.SILENT ({flag})", uid_set(uids));
        self.exchange(&command, |_| {}).await
    }

    pub(crate) async fn create_folder(&mut self, name: &str) -> Result<(), MailError> {
        self.session.create(name).await?;
        Ok(self.session.subscribe(name).await?)
    }

    /// Moves a message out of the selected folder.
    pub(crate) async fn move_to(&mut self, uid: u32, target: &str) -> Result<(), MailError> {
        if self.abilities.moves {
            self.session.uid_mv(uid.to_string(), target).await?;
            return Ok(());
        }
        self.session.uid_copy(uid.to_string(), target).await?;
        self.set_flag(&[uid], "\\Deleted", true).await?;
        // A plain EXPUNGE would also erase messages other clients marked.
        if self.abilities.uidplus {
            self.exchange(&format!("UID EXPUNGE {uid}"), |_| {}).await?;
        }
        Ok(())
    }
}
