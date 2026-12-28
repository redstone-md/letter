//! Finding messages again by what they say, in the folder that is open.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::MessageKey;

use super::{connection::ImapConnection, ranges::uid_set, reading::Depth, wire::Fetched};
use crate::{
    domain::{error::MailError, message::ReadStage},
    infrastructure::parsing::MimeParser,
};

/// Names that are looked for with one command.
const AT_ONCE: usize = 20;
/// A name that fits more messages than this was made to do so: servers look
/// for a part of the Message-ID, and "a" is a part of most.
const MOST: usize = 50;

/// A message to be found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sought {
    pub key: MessageKey,
    pub rfc_id: String,
    /// What to ask for when the Message-ID is no use.
    pub build: Option<Build>,
}

/// What `COPY` leaves as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Build {
    pub size: u32,
    pub internal_date: Option<DateTime<Utc>>,
}

impl ImapConnection {
    /// The UIDs that each of these messages of one account has in the open
    /// folder, in ascending order. Those without any are absent.
    pub(crate) async fn twins(
        &mut self,
        sought: &[Sought],
    ) -> Result<HashMap<MessageKey, Vec<u32>>, MailError> {
        let mut found = HashMap::new();
        let named: Vec<_> = sought
            .iter()
            .filter_map(|sought| Some((sought, criterion(sought)?)))
            .collect();
        for share in named.chunks(AT_ONCE) {
            let criteria: Vec<&str> = share.iter().map(|(_, text)| text.as_str()).collect();
            let hits = self.search(&any_of(&criteria)).await?;
            if hits.len() <= MOST {
                self.sort_out(share.iter().map(|(sought, _)| *sought), hits, &mut found)
                    .await?;
                continue;
            }
            for (sought, text) in share {
                let hits = self.search(text).await?;
                if hits.len() > MOST {
                    found.insert(sought.key.clone(), hits);
                } else {
                    self.sort_out([*sought].into_iter(), hits, &mut found)
                        .await?;
                }
            }
        }
        Ok(found)
    }

    /// Reads the headers of what was hit and keeps the messages themselves.
    async fn sort_out<'a>(
        &mut self,
        sought: impl Iterator<Item = &'a Sought>,
        hits: Vec<u32>,
        found: &mut HashMap<MessageKey, Vec<u32>>,
    ) -> Result<(), MailError> {
        let keys: BTreeSet<&MessageKey> = sought.map(|sought| &sought.key).collect();
        let Some(account) = keys.first().map(|key| key.account().clone()) else {
            return Ok(());
        };
        for message in self.fetch(&hits, Depth::Headers).await? {
            let key = match message.gmail_id {
                Some(id) => Some(MessageKey::gmail(account.clone(), id)),
                None => key_of(&account, &message.raw),
            };
            if let Some(key) = key.filter(|key| keys.contains(key)) {
                let uids = found.entry(key).or_default();
                if !uids.contains(&message.uid) {
                    uids.push(message.uid);
                }
            }
        }
        Ok(())
    }

    /// Size and arrival of messages of the open folder.
    pub(crate) async fn builds(&mut self, uids: &[u32]) -> Result<HashMap<u32, Build>, MailError> {
        let mut builds = HashMap::new();
        if uids.is_empty() {
            return Ok(builds);
        }
        let command = format!("UID FETCH {} (UID RFC822.SIZE INTERNALDATE)", uid_set(uids));
        self.exchange(&command, |response| {
            if let Some(message) = Fetched::of(response)
                && let (Some(uid), Some(size)) = (message.uid(), message.size())
            {
                let internal_date = message.internal_date();
                builds.insert(
                    uid,
                    Build {
                        size,
                        internal_date,
                    },
                );
            }
        })
        .await?;
        Ok(builds)
    }
}

fn key_of(account: &AccountId, header: &[u8]) -> Option<MessageKey> {
    let message = MimeParser.parse(header, None, ReadStage::Headers)?;
    Some(MessageKey::of(account.clone(), &message.content))
}

/// `None` for a name that cannot be asked for. The id comes from the sender
/// and must not become a command.
fn criterion(sought: &Sought) -> Option<String> {
    if let Some(id) = sought.key.gmail_id() {
        return Some(format!("X-GM-MSGID {id}"));
    }
    let id = sought.rfc_id.trim();
    let is_strange = |letter: char| !letter.is_ascii_graphic() || "\"\\".contains(letter);
    // Without a Message-ID, the store made one up that no server knows.
    let is_usable = sought.key.has_message_id()
        && !id.is_empty()
        && id.len() <= 250
        && !id.contains(is_strange);
    if is_usable {
        return Some(format!("HEADER Message-ID \"{id}\""));
    }
    let Build {
        size,
        internal_date,
    } = sought.build?;
    // Servers compare the day in a time zone of their own.
    let day = |days| {
        let day = internal_date?.checked_add_signed(TimeDelta::days(days))?;
        Some(day.format("%-d-%b-%Y"))
    };
    Some(format!(
        "(LARGER {} SMALLER {} SINCE {} BEFORE {})",
        size.checked_sub(1)?,
        size.checked_add(1)?,
        day(-1)?,
        day(2)?
    ))
}

fn any_of(criteria: &[&str]) -> String {
    let (last, others) = criteria.split_last().unwrap_or((&"NOT ALL", &[]));
    let mut query = String::new();
    for criterion in others {
        query += "OR ";
        query += criterion;
        query += " ";
    }
    query + last
}
