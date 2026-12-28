//! Which mail a connected program may read.

use std::{collections::BTreeSet, sync::Arc};

use letter_core::{AccountId, ContentMark, FactRecord, MailKind, PortError};
use letter_mail::{
    AnalysisState, FolderRole, MailError, MailScope, MailStore, Message, MessageId, MessageSummary,
};

/// One account is searched no deeper than this for mail that may be shown, so
/// that thousands of held back messages cost little.
const DEEPEST_PAGE: usize = 1000;

/// What the user lets connected programs read. By default nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramAccess {
    pub accounts: BTreeSet<AccountId>,
    /// Also mail with one-time codes and about sign-ins.
    pub security_mail: bool,
}

/// Asked again for every request, so that a program which is already running
/// loses what the user takes back. A plain [`ProgramAccess`] never changes.
pub trait ProgramRights: Send + Sync {
    /// An error hands out nothing.
    fn current(&self) -> Result<ProgramAccess, PortError>;
}

impl ProgramRights for ProgramAccess {
    fn current(&self) -> Result<ProgramAccess, PortError> {
        Ok(self.clone())
    }
}

/// Every account with all its mail, for the server without a choice.
pub(super) struct Everything(pub Arc<MailStore>);

impl ProgramRights for Everything {
    fn current(&self) -> Result<ProgramAccess, PortError> {
        let folders = self.0.folders(None).map_err(PortError::unavailable)?;
        Ok(ProgramAccess {
            accounts: folders.into_iter().map(|folder| folder.account).collect(),
            security_mail: true,
        })
    }
}

/// The mail in the store, seen with the rights of one request.
pub(super) struct AllowedMail<'a> {
    store: &'a MailStore,
    access: ProgramAccess,
}

impl<'a> AllowedMail<'a> {
    pub fn new(store: &'a MailStore, access: ProgramAccess) -> Self {
        Self { store, access }
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<MessageSummary>, MailError> {
        self.newest(limit, |account, page| {
            self.store.search(Some(account), query, page)
        })
    }

    pub fn inbox(&self, limit: usize) -> Result<Vec<MessageSummary>, MailError> {
        self.newest(limit, |account, page| {
            let scope = MailScope::Role {
                account: Some(account.clone()),
                role: FolderRole::Inbox,
            };
            self.store.list(&scope, page)
        })
    }

    /// `None` for mail that does not exist and for mail that is held back
    /// alike: an id that was guessed must not tell which of them it is.
    pub fn message(&self, id: MessageId) -> Result<Option<Message>, MailError> {
        // The text is read before the check. If more of it arrives in between,
        // the message waits for its analysis again and is held back.
        let message = match self.store.message(id) {
            Err(MailError::MessageNotFound(_)) => return Ok(None),
            found => found?,
        };
        let is_allowed = self.allows(id, &message.account)?;
        Ok(is_allowed.then_some(message))
    }

    /// The newest allowed messages of all accounts. `fetch` returns the newest
    /// ones of an account, up to a number.
    fn newest(
        &self,
        limit: usize,
        fetch: impl Fn(&AccountId, usize) -> Result<Vec<MessageSummary>, MailError>,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let mut found = Vec::new();
        for account in &self.access.accounts {
            found.extend(self.newest_of(account, limit, &fetch)?);
        }
        // Ids follow the date.
        found.sort_by_key(|message| std::cmp::Reverse(message.id));
        found.truncate(limit);
        Ok(found)
    }

    fn newest_of(
        &self,
        account: &AccountId,
        limit: usize,
        fetch: impl Fn(&AccountId, usize) -> Result<Vec<MessageSummary>, MailError>,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let mut page = limit;
        loop {
            let rows = fetch(account, page)?;
            let is_last = rows.len() < page || page >= DEEPEST_PAGE;
            let mut allowed = Vec::new();
            for row in rows {
                if allowed.len() < limit && self.allows(row.id, &row.account)? {
                    allowed.push(row);
                }
            }
            if is_last || allowed.len() == limit {
                return Ok(allowed);
            }
            page = (page * 4).min(DEEPEST_PAGE);
        }
    }

    fn allows(&self, id: MessageId, account: &AccountId) -> Result<bool, MailError> {
        if !self.access.accounts.contains(account) {
            return Ok(false);
        }
        if self.access.security_mail {
            return Ok(true);
        }
        match self.store.analysis_state(id) {
            Ok(AnalysisState::Done) => Ok(is_harmless(&self.store.facts(id)?)),
            Ok(AnalysisState::Waiting | AnalysisState::Failed)
            | Err(MailError::MessageNotFound(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }
}

/// Whether the analysis looked for codes and sign-ins and found none. Older
/// analyses have no `TYPE` line, and a kind that only a newer program knows
/// proves nothing.
fn is_harmless(facts: &[FactRecord]) -> bool {
    let words_of = |kind| {
        facts
            .iter()
            .filter(move |fact| fact.kind == kind)
            .map(|fact| fact.value.as_str())
    };
    let is_known = words_of(FactRecord::TYPE).next().is_some();
    let is_other_kind = words_of(FactRecord::TYPE)
        .all(|word| MailKind::from_word(word).is_some_and(|kind| kind != MailKind::Security));
    let is_secret = |word| {
        [ContentMark::Code, ContentMark::SignIn]
            .map(ContentMark::word)
            .contains(&word)
    };
    is_known && is_other_kind && !words_of(FactRecord::MARK).any(is_secret)
}
