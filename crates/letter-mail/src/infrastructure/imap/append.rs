//! Uploads messages to the server.

use async_imap::{
    error::Error,
    imap_proto::{Response, ResponseCode, rfc4315::UidSetMember},
};
use tokio::io::AsyncWriteExt;

use super::{connection::ImapConnection, wire::end_of};
use crate::domain::error::MailError;

/// The numbering of a folder and a number in it.
pub(crate) type Place = (u32, u32);

impl ImapConnection {
    pub(crate) async fn append_seen(&mut self, folder: &str, raw: &[u8]) -> Result<(), MailError> {
        self.append(folder, "(\\Seen)", raw).await.map(drop)
    }

    /// Puts a message into a folder as if it had just arrived there.
    pub(crate) async fn append_unread(
        &mut self,
        folder: &str,
        raw: &[u8],
    ) -> Result<(), MailError> {
        self.append(folder, "()", raw).await.map(drop)
    }

    /// Uploads a version of a draft and returns where it stands, if the server
    /// says so (`APPENDUID`, RFC 4315).
    pub(crate) async fn append_draft(
        &mut self,
        folder: &str,
        raw: &[u8],
    ) -> Result<Option<Place>, MailError> {
        self.append(folder, "(\\Draft \\Seen)", raw).await
    }

    /// The library's own method hides where the message went, and why a server
    /// did not want it.
    async fn append(
        &mut self,
        folder: &str,
        flags: &str,
        raw: &[u8],
    ) -> Result<Option<Place>, MailError> {
        let command = format!("APPEND {} {flags} {{{}}}", quoted(folder)?, raw.len());
        let tag = self.session.run_command(command).await?;
        let mut is_out = false;
        loop {
            let answer = self.session.read_response().await;
            let response = answer
                .map_err(|error| self.fault(error))?
                .ok_or(Error::ConnectionLost)?;
            if let Some(result) = end_of(response.parsed(), &tag) {
                result?;
                return Ok(match response.parsed() {
                    Response::Done { outcome, .. } => outcome.code.as_ref().and_then(place_of),
                    _ => None,
                });
            }
            if !is_out && matches!(response.parsed(), Response::Continue(_)) {
                let stream = self.session.get_mut();
                let sending = async {
                    stream.write_all(raw).await?;
                    stream.write_all(b"\r\n").await?;
                    stream.flush().await
                };
                sending.await.map_err(|error| self.fault(error))?;
                is_out = true;
            }
        }
    }
}

fn place_of(code: &ResponseCode<'_>) -> Option<Place> {
    let ResponseCode::AppendUid(validity, uids) = code else {
        return None;
    };
    match uids.as_slice() {
        [UidSetMember::Uid(uid)] => Some((*validity, *uid)),
        [UidSetMember::UidRange(range)] => Some((*validity, *range.start())),
        _ => None,
    }
}

fn quoted(name: &str) -> Result<String, MailError> {
    if name.contains(char::is_control) {
        return Err(MailError::Refused("the folder name is unusable".into()));
    }
    let name = name.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!("\"{name}\""))
}
