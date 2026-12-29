//! Moves, flags, labels and new folders on the server.

use super::{connection::ImapConnection, copied::Copied, ranges::uid_set};
use crate::domain::error::MailError;

/// So many UIDs fit into one line that every server accepts.
const IN_ONE_LINE: usize = 500;

/// A change of messages in the folder that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command<'a> {
    Flag {
        name: &'a str,
        on: bool,
    },
    /// Gmail only.
    Label {
        name: &'a str,
        on: bool,
    },
    Copy {
        to: &'a str,
    },
    /// Only where `can_move`.
    Move {
        to: &'a str,
    },
    /// Deletes for ever.
    Erase,
}

impl ImapConnection {
    /// Whether the server moves a message in one step. Otherwise it is copied,
    /// and then the original is erased.
    pub(crate) fn can_move(&self) -> bool {
        self.abilities.moves
    }

    /// Runs a change and returns where the messages went, if the server says
    /// so. After a refusal, some of them may be changed nevertheless.
    pub(crate) async fn change(
        &mut self,
        change: Command<'_>,
        uids: &[u32],
    ) -> Result<Copied, MailError> {
        let mut copied = Copied::default();
        if uids.is_empty() {
            return Ok(copied);
        }
        let set = uid_set(uids);
        let sign = |on| if on { '+' } else { '-' };
        let command = match change {
            Command::Flag { name, on } => {
                format!("UID STORE {set} {}FLAGS.SILENT ({name})", sign(on))
            }
            Command::Label { name, on } => {
                format!("UID STORE {set} {}X-GM-LABELS ({})", sign(on), label(name)?)
            }
            Command::Copy { to } => format!("UID COPY {set} {}", quoted(to)?),
            Command::Move { to } => format!("UID MOVE {set} {}", quoted(to)?),
            Command::Erase => {
                self.erase(uids).await?;
                return Ok(copied);
            }
        };
        self.exchange(&command, |response| copied.heed(response))
            .await?;
        // Only servers with UIDPLUS promise what the answer means.
        Ok(if self.abilities.uidplus {
            copied
        } else {
            Copied::default()
        })
    }

    pub(crate) async fn set_flag(
        &mut self,
        uids: &[u32],
        flag: &str,
        enabled: bool,
    ) -> Result<(), MailError> {
        let change = Command::Flag {
            name: flag,
            on: enabled,
        };
        self.change(change, uids).await.map(drop)
    }

    pub(crate) async fn create_folder(&mut self, name: &str) -> Result<(), MailError> {
        let created = self.session.create(name).await;
        created.map_err(|error| self.refused(error))?;
        let subscribed = self.session.subscribe(name).await;
        subscribed.map_err(|error| self.refused(error))
    }

    /// Moves a message out of the selected folder.
    pub(crate) async fn move_to(&mut self, uid: u32, target: &str) -> Result<(), MailError> {
        if self.can_move() {
            self.change(Command::Move { to: target }, &[uid]).await?;
            return Ok(());
        }
        self.copy_to(uid, target).await?;
        self.erase(&[uid]).await
    }

    pub(crate) async fn copy_to(&mut self, uid: u32, target: &str) -> Result<(), MailError> {
        let copy = Command::Copy { to: target };
        self.change(copy, &[uid]).await.map(drop)
    }

    async fn erase(&mut self, uids: &[u32]) -> Result<(), MailError> {
        const DELETED: &str = "\\Deleted";
        if self.abilities.uidplus {
            Box::pin(self.set_flag(uids, DELETED, true)).await?;
            let command = format!("UID EXPUNGE {}", uid_set(uids));
            return self.exchange(&command, |_| {}).await;
        }
        // A plain EXPUNGE also erases what other programs marked, so their
        // marks are taken off for a moment. If the line breaks just then, their
        // messages stay, which is the lesser harm.
        let mut others = self.search("DELETED").await?;
        others.retain(|uid| !uids.contains(uid));
        for share in others.chunks(IN_ONE_LINE) {
            Box::pin(self.set_flag(share, DELETED, false)).await?;
        }
        Box::pin(self.set_flag(uids, DELETED, true)).await?;
        let erased = self.exchange("EXPUNGE", |_| {}).await;
        for share in others.chunks(IN_ONE_LINE) {
            Box::pin(self.set_flag(share, DELETED, true)).await?;
        }
        erased
    }
}

/// Labels of Gmail itself, such as `\Inbox`, are written without quotes.
fn label(name: &str) -> Result<String, MailError> {
    let is_own = name
        .strip_prefix('\\')
        .is_some_and(|word| !word.is_empty() && word.chars().all(|l| l.is_ascii_alphanumeric()));
    if is_own {
        Ok(name.to_owned())
    } else {
        quoted(name)
    }
}

fn quoted(name: &str) -> Result<String, MailError> {
    if name.chars().any(char::is_control) {
        return Err(MailError::UnknownFolder(name.escape_default().to_string()));
    }
    Ok(format!(
        "\"{}\"",
        name.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}
