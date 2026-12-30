//! One command and its answers.

use async_imap::{
    error::Error,
    imap_proto::{MailboxDatum, Response},
};
use tokio::io::AsyncWriteExt;

use super::{connection::ImapConnection, wire::end_of};
use crate::domain::error::MailError;

/// Bytes that no quoted text can hold, and the command behind them.
pub(super) type Literal<'a> = (&'a [u8], &'a str);

impl ImapConnection {
    /// Runs a command, hands every answer to `take`, the last one included, and
    /// returns its result.
    ///
    /// The library's own methods for reading and marking messages ignore a
    /// refusal and a connection that ends in the middle. Mail would be missing
    /// without an error.
    pub(super) async fn exchange(
        &mut self,
        command: &str,
        take: impl FnMut(&Response<'_>),
    ) -> Result<(), MailError> {
        self.exchange_literals(command, &[], take).await
    }

    /// `exchange` for a command with literals (RFC 3501, 4.3). Each is sent
    /// when the server asks for it; it may refuse the command before.
    pub(super) async fn exchange_literals(
        &mut self,
        command: &str,
        literals: &[Literal<'_>],
        mut take: impl FnMut(&Response<'_>),
    ) -> Result<(), MailError> {
        let mut waiting = literals.iter();
        let announced = |next: Option<&Literal<'_>>| {
            next.map_or(String::new(), |(bytes, _)| format!(" {{{}}}", bytes.len()))
        };
        let first = format!("{command}{}", announced(literals.first()));
        let tag = self.session.run_command(first).await?;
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
            if matches!(response.parsed(), Response::Continue(_))
                && let Some((bytes, behind)) = waiting.next()
            {
                let line = format!("{behind}{}\r\n", announced(waiting.as_slice().first()));
                let stream = self.session.get_mut();
                let sending = async {
                    stream.write_all(bytes).await?;
                    stream.write_all(line.as_bytes()).await?;
                    stream.flush().await
                };
                sending.await.map_err(|error| self.fault(error))?;
            }
        }
    }
}
