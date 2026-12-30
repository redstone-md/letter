//! Which of the unfinished letters is highlighted, and opening one.

use gpui::Context;
use letter_accounts::AccountId;
use letter_mail::{DraftId, ListedDraft, MessageId};

use crate::session::{Session, writing::goes_by_itself};

/// Tells one draft from another while the list changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Name {
    Here(DraftId),
    Elsewhere(AccountId, MessageId),
}

impl Name {
    pub fn of(draft: &ListedDraft) -> Self {
        match draft {
            ListedDraft::Here(draft) => Self::Here(draft.id),
            ListedDraft::Elsewhere(message, _) => {
                Self::Elsewhere(message.account.clone(), message.id)
            }
        }
    }
}

/// `Session::area::<Cursor>()`.
#[derive(Default)]
struct Cursor(Option<Name>);

impl Session {
    /// What is still to be written. A letter that waits to leave is done.
    pub fn unfinished_letters(&self) -> usize {
        let is_leaving = |draft: &&ListedDraft| match draft {
            ListedDraft::Here(draft) => {
                let letter = self.writing.letter_of(draft.id);
                letter.is_some_and(goes_by_itself)
            }
            ListedDraft::Elsewhere(..) => false,
        };
        let drafts = self.mail.drafts.iter();
        drafts.filter(|draft| !is_leaving(draft)).count()
    }

    /// False while drafts of a server may be missing in the list.
    pub fn has_all_drafts(&self) -> bool {
        self.without_drafts().next().is_none()
    }

    /// The addresses of mailboxes whose drafts on the server are not here.
    pub fn without_drafts(&self) -> impl Iterator<Item = &str> {
        let missing = self.accounts.iter().filter(|account| {
            let held = self.mail.holdings.get(&account.id);
            !held.is_some_and(|held| held.are_drafts_read)
        });
        missing.map(|account| account.address.as_str())
    }

    /// The highlighted draft; the first one until somebody chose another.
    pub fn draft_cursor(&self) -> Option<usize> {
        let chosen = self.area::<Cursor>().and_then(|cursor| cursor.0.as_ref());
        let mut drafts = self.mail.drafts.iter().map(Name::of);
        let index = chosen.and_then(|chosen| drafts.position(|name| name == *chosen));
        index.or((!self.mail.drafts.is_empty()).then_some(0))
    }

    pub(super) fn step_drafts(&mut self, forward: bool, cx: &mut Context<Self>) {
        let last = self.mail.drafts.len().saturating_sub(1);
        let next = self.draft_cursor().map(|index| {
            if forward {
                (index + 1).min(last)
            } else {
                index.saturating_sub(1)
            }
        });
        let name = next.map(|index| Name::of(&self.mail.drafts[index]));
        *self.area_mut() = Cursor(name);
        cx.notify();
    }

    pub(super) fn open_draft_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(name) = self.mail.drafts.get(index).map(Name::of) else {
            return;
        };
        *self.area_mut() = Cursor(Some(name.clone()));
        match name {
            Name::Here(id) => self.open_draft(id, cx),
            Name::Elsewhere(account, message) => self.adopt_draft(&account, message, cx),
        }
    }
}
