//! Commands that read messages. All of them leave the mailbox as it is.

use std::{collections::BTreeMap, ops::RangeInclusive};

use async_imap::imap_proto::{MailboxDatum, Response};
use chrono::NaiveDate;

use super::{
    connection::ImapConnection,
    excerpt::{PartBytes, TextPart, assemble},
    ranges::{FlagsByUid, uid_set},
    remote_message::RemoteMessage,
    wire::Fetched,
};
use crate::domain::{error::MailError, message::ReadStage};

/// Bodies are read up to this size. The rest stays on the server until
/// somebody opens the message.
const MAX_BODY_BYTES: u32 = 512 * 1024;

/// Smaller messages are read whole at once, which saves the way back for the
/// rest. The styles of a designed mail often take more than 16 kB before its
/// first word.
const SMALL_MESSAGE_BYTES: u32 = 128 * 1024;

/// How much of a message is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Depth {
    Headers,
    /// The headers with the beginning and the end of the first text.
    Text,
    /// Everything up to the reading limit.
    Body,
}

impl ImapConnection {
    /// Flags of the messages at these positions of the folder.
    pub(crate) async fn list(
        &mut self,
        positions: RangeInclusive<u32>,
    ) -> Result<FlagsByUid, MailError> {
        let (first, last) = positions.into_inner();
        self.flags(&format!("FETCH {first}:{last} (UID FLAGS)"))
            .await
    }

    /// Flags of all messages that changed after `modseq` (RFC 7162).
    pub(crate) async fn changes_since(&mut self, modseq: u64) -> Result<FlagsByUid, MailError> {
        self.flags(&format!(
            "UID FETCH 1:* (UID FLAGS) (CHANGEDSINCE {modseq})"
        ))
        .await
    }

    /// Flags of those of these messages that the folder still lists.
    pub(crate) async fn flags_of(&mut self, uids: &[u32]) -> Result<FlagsByUid, MailError> {
        let command = format!("UID FETCH {} (UID FLAGS)", uid_set(uids));
        let mut listed = self.flags(&command).await?;
        // The server may mention others in passing.
        listed.retain(|uid, _| uids.contains(uid));
        Ok(listed)
    }

    async fn flags(&mut self, command: &str) -> Result<FlagsByUid, MailError> {
        let mut found = FlagsByUid::new();
        self.exchange(command, |response| {
            if let Some(message) = Fetched::of(response)
                && let Some(uid) = message.uid()
            {
                // A message that is left out here counts as deleted. One whose
                // flags cannot be read counts as unread instead.
                let known = found.entry(uid).or_default();
                *known = message.flags().unwrap_or(*known);
            }
        })
        .await?;
        Ok(found)
    }

    pub(crate) async fn unread_or_starred(&mut self) -> Result<Vec<u32>, MailError> {
        self.search("OR UNSEEN FLAGGED").await
    }

    /// Messages that the server received on this day or later.
    pub(crate) async fn received_since(&mut self, day: NaiveDate) -> Result<Vec<u32>, MailError> {
        self.search(&format!("SINCE {}", day.format("%-d-%b-%Y")))
            .await
    }

    /// Finds a message by its Message-ID in the selected folder.
    pub(crate) async fn find(&mut self, rfc_id: &str) -> Result<Option<u32>, MailError> {
        // The id comes from the sender and must not become a command.
        if rfc_id.contains(|letter: char| letter.is_control() || "\"\\".contains(letter)) {
            return Ok(None);
        }
        let found = self
            .search(&format!("HEADER Message-ID \"{rfc_id}\""))
            .await?;
        Ok(found.last().copied())
    }

    /// UIDs in ascending order.
    pub(super) async fn search(&mut self, query: &str) -> Result<Vec<u32>, MailError> {
        let mut found = Vec::new();
        self.exchange(&format!("UID SEARCH {query}"), |response| {
            if let Response::MailboxData(MailboxDatum::Search(uids)) = response {
                found.extend_from_slice(uids);
            }
        })
        .await?;
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }

    /// Reads messages of the folder that is open, oldest first. Those that no
    /// longer exist are absent.
    pub(crate) async fn fetch(
        &mut self,
        uids: &[u32],
        depth: Depth,
    ) -> Result<Vec<RemoteMessage>, MailError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let mut messages = match depth {
            Depth::Headers => self.headers(uids).await?.into_values().collect(),
            Depth::Body => self.bodies(uids).await?,
            Depth::Text => {
                let sizes = self.sizes(uids).await?;
                let (small, large): (Vec<_>, Vec<_>) = sizes
                    .into_iter()
                    .partition(|(_, size)| *size <= SMALL_MESSAGE_BYTES);
                let only_uids =
                    |sized: Vec<(u32, u32)>| sized.into_iter().map(|(uid, _)| uid).collect();
                let (small, large): (Vec<u32>, Vec<u32>) = (only_uids(small), only_uids(large));
                let mut messages = self.bodies(&small).await?;
                messages.extend(self.excerpts(&large).await?);
                messages
            }
        };
        messages.sort_by_key(|message| message.uid);
        Ok(messages)
    }

    /// The whole source of a message in the selected folder.
    pub(crate) async fn source(&mut self, uid: u32) -> Result<Option<Vec<u8>>, MailError> {
        let mut source = None;
        self.exchange(&format!("UID FETCH {uid} (UID BODY.PEEK[])"), |response| {
            if let Some(message) = Fetched::of(response).filter(|found| found.uid() == Some(uid)) {
                source = message.body().map(<[u8]>::to_vec).or(source.take());
            }
        })
        .await?;
        Ok(source)
    }

    /// Bytes of messages of the open folder, each with its UID.
    pub(crate) async fn sizes(&mut self, uids: &[u32]) -> Result<Vec<(u32, u32)>, MailError> {
        let mut sizes = Vec::with_capacity(uids.len());
        if uids.is_empty() {
            return Ok(sizes);
        }
        let command = format!("UID FETCH {} (UID RFC822.SIZE)", uid_set(uids));
        self.exchange(&command, |response| {
            if let Some(message) = Fetched::of(response)
                && let (Some(uid), Some(size)) = (message.uid(), message.size())
            {
                sizes.push((uid, size));
            }
        })
        .await?;
        Ok(sizes)
    }

    async fn bodies(&mut self, uids: &[u32]) -> Result<Vec<RemoteMessage>, MailError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let mut messages = Vec::with_capacity(uids.len());
        let command = format!(
            "UID FETCH {} ({} BODY.PEEK[]<0.{MAX_BODY_BYTES}>)",
            uid_set(uids),
            self.base_items()
        );
        self.exchange(&command, |response| {
            if let Some(message) = Fetched::of(response)
                && let Some(raw) = message.body()
            {
                let is_cut = raw.len() >= MAX_BODY_BYTES as usize;
                let stage = if is_cut {
                    ReadStage::Cut
                } else {
                    ReadStage::Complete
                };
                messages.extend(remote(&message, stage, raw.to_vec()));
            }
        })
        .await?;
        Ok(messages)
    }

    async fn headers(&mut self, uids: &[u32]) -> Result<BTreeMap<u32, RemoteMessage>, MailError> {
        let mut messages = BTreeMap::new();
        let command = format!(
            "UID FETCH {} ({} BODY.PEEK[HEADER])",
            uid_set(uids),
            self.base_items()
        );
        self.exchange(&command, |response| {
            if let Some(message) = Fetched::of(response)
                && let Some(raw) = message.header()
                && let Some(message) = remote(&message, ReadStage::Headers, raw.to_vec())
            {
                messages.insert(message.uid, message);
            }
        })
        .await?;
        Ok(messages)
    }

    async fn excerpts(&mut self, uids: &[u32]) -> Result<Vec<RemoteMessage>, MailError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let mut messages = self.headers(uids).await?;
        let mut by_part = BTreeMap::<String, Vec<u32>>::new();
        let command = format!("UID FETCH {} (UID BODYSTRUCTURE)", uid_set(uids));
        self.exchange(&command, |response| {
            if let Some(message) = Fetched::of(response)
                && let (Some(uid), Some(structure)) = (message.uid(), message.structure())
                && let Some(part) = TextPart::first(structure)
            {
                // Messages that need the same question are asked together.
                by_part.entry(part.query()).or_default().push(uid);
            }
        })
        .await?;
        let mut parts = BTreeMap::<u32, PartBytes>::new();
        for (query, uids) in by_part {
            let command = format!("UID FETCH {} {query}", uid_set(&uids));
            self.exchange(&command, |response| {
                if let Some(message) = Fetched::of(response)
                    && let (Some(uid), Some(head)) = (message.uid(), message.part(true))
                {
                    let bytes = |found: Option<&[u8]>| found.unwrap_or_default().to_vec();
                    let part = PartBytes {
                        mime: bytes(message.mime()),
                        head: head.to_vec(),
                        tail: bytes(message.part(false)),
                    };
                    parts.insert(uid, part);
                }
            })
            .await?;
        }
        for (uid, message) in &mut messages {
            message.raw = assemble(&message.raw, parts.get(uid));
            message.stage = ReadStage::Excerpt;
        }
        Ok(messages.into_values().collect())
    }

    fn base_items(&self) -> &'static str {
        if self.abilities.gmail {
            "UID FLAGS INTERNALDATE X-GM-MSGID"
        } else {
            "UID FLAGS INTERNALDATE"
        }
    }
}

fn remote(message: &Fetched<'_>, stage: ReadStage, raw: Vec<u8>) -> Option<RemoteMessage> {
    let (seen, flagged) = message.flags().unwrap_or_default();
    Some(RemoteMessage {
        uid: message.uid()?,
        gmail_id: message.gmail_id(),
        seen,
        flagged,
        internal_date: message.internal_date(),
        stage,
        raw,
    })
}
