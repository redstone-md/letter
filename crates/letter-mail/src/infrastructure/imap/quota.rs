//! How full the mailbox is (RFC 9208, and RFC 2087 before it).

use async_imap::imap_proto::{
    Response,
    rfc2087::{QuotaResource, QuotaResourceName},
};
use chrono::Utc;

use super::{connection::ImapConnection, folders::INBOX};
use crate::domain::{
    error::MailError,
    space::{MailboxSpace, Usage},
};

/// The unit of `STORAGE`.
const STORAGE_UNIT: u64 = 1024;

impl ImapConnection {
    /// The limits that new mail in the inbox meets. A server without quotas
    /// names none.
    pub(crate) async fn space(&mut self) -> Result<MailboxSpace, MailError> {
        let mut space = MailboxSpace {
            measured_at: Utc::now(),
            bytes: None,
            messages: None,
        };
        if !self.abilities.quota {
            return Ok(space);
        }
        let question = format!("GETQUOTAROOT {INBOX}");
        let asked = self.exchange(&question, |response| {
            if let Response::Quota(quota) = response {
                quota.resources.iter().for_each(|it| space.add(it));
            }
        });
        match asked.await {
            // Announced, but not offered to this user.
            Ok(()) | Err(MailError::Refused(_)) => Ok(space),
            Err(error) => Err(error),
        }
    }
}

impl MailboxSpace {
    /// Of several limits the one that is reached first counts.
    fn add(&mut self, resource: &QuotaResource<'_>) {
        let (known, unit) = match resource.name {
            QuotaResourceName::Storage => (&mut self.bytes, STORAGE_UNIT),
            QuotaResourceName::Message => (&mut self.messages, 1),
            QuotaResourceName::Atom(_) => return,
        };
        // Written by servers that set no limit.
        if resource.limit == 0 {
            return;
        }
        let usage = Usage {
            used: resource.usage.saturating_mul(unit),
            limit: resource.limit.saturating_mul(unit),
        };
        if known.is_none_or(|known| usage.percent() > known.percent()) {
            *known = Some(usage);
        }
    }
}
