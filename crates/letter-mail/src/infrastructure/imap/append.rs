//! Uploads messages to the server.

use super::connection::ImapConnection;
use crate::domain::error::MailError;

impl ImapConnection {
    pub(crate) async fn append_seen(&mut self, folder: &str, raw: &[u8]) -> Result<(), MailError> {
        let flags = Some("(\\Seen)");
        Ok(self.session.append(folder, flags, None, raw).await?)
    }

    /// Puts a message into a folder as if it had just arrived there.
    pub(crate) async fn append_unread(
        &mut self,
        folder: &str,
        raw: &[u8],
    ) -> Result<(), MailError> {
        Ok(self.session.append(folder, None, None, raw).await?)
    }
}
