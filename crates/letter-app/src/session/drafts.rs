//! Messages that are being written: kept here until they are sent.

use chrono::Utc;
use gpui::{AppContext, Context, Task};
use letter_accounts::{Account, AccountId};
use letter_core::{AddressPattern, PortError};
use letter_mail::{Correspondent, FolderRole, KeptDraft, MailScope, StoredDraft};
use letter_work::WorkStore;
use rust_i18n::t;

use super::{Page, Session};

/// People that are offered while a recipient is typed.
const KNOWN_PEOPLE: usize = 5000;

/// What the composer works with besides its fields.
#[derive(Default)]
pub struct Writing {
    /// The drafts of this computer, the one changed last first.
    pub drafts: Vec<StoredDraft>,
    /// The draft that the composer shall show next.
    pub(crate) to_open: Option<StoredDraft>,
    /// The newest exchange first.
    pub people: Vec<Correspondent>,
    /// The last change on its way to the disk.
    saving: Option<Task<()>>,
}

/// A new draft without a word in it.
pub fn blank() -> StoredDraft {
    let now = Utc::now();
    StoredDraft {
        id: now.timestamp_micros(),
        changed_at: now,
        draft: KeptDraft::default(),
    }
}

impl Session {
    pub(super) fn load_drafts(&mut self) {
        match self.services.work.drafts() {
            Ok(drafts) => self.writing.drafts = drafts,
            Err(error) => self.report(error),
        }
    }

    /// Opens the composer, with a new message or with a draft.
    pub fn compose(&mut self, draft: Option<StoredDraft>, cx: &mut Context<Self>) {
        self.writing.to_open = Some(draft.unwrap_or_else(blank));
        self.show(Page::Compose, cx);
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move { store.correspondents(KNOWN_PEOPLE) });
        cx.spawn(async move |this, cx| {
            let people = reading.await;
            this.update(cx, |session, cx| {
                match people {
                    Ok(people) => session.writing.people = people,
                    Err(error) => session.report(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Writes one change after the other, so that an older version never
    /// replaces a newer one. `done` runs once it is on the disk.
    fn write_draft(
        &mut self,
        change: impl FnOnce(&WorkStore) -> Result<(), PortError> + Send + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let before = self.writing.saving.take();
        let work = self.services.work.clone();
        self.writing.saving = Some(cx.spawn(async move |this, cx| {
            if let Some(before) = before {
                before.await;
            }
            let written = cx.background_spawn(async move { change(&work) }).await;
            this.update(cx, |session, cx| {
                match written {
                    Ok(()) => done(session, cx),
                    Err(error) => session.report(error),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Stores a draft in place of its last version. Told to the user only when
    /// they put it away.
    pub fn keep_draft(&mut self, draft: StoredDraft, is_told: bool, cx: &mut Context<Self>) {
        self.writing.drafts.retain(|known| known.id != draft.id);
        self.writing.drafts.insert(0, draft.clone());
        let change = move |work: &WorkStore| work.save_draft(&draft);
        self.write_draft(change, cx, move |session, cx| {
            if is_told {
                session.inform(t!("compose.kept"), cx);
            }
        });
    }

    /// Forgets a draft that was sent or emptied.
    pub fn drop_draft(&mut self, id: i64, cx: &mut Context<Self>) {
        self.writing.drafts.retain(|known| known.id != id);
        self.write_draft(move |work| work.remove_draft(id), cx, |_, _| {});
    }

    /// Deletes a draft at the wish of the user, who can take that back.
    pub fn delete_draft(&mut self, draft: StoredDraft, cx: &mut Context<Self>) {
        let id = draft.id;
        self.writing.drafts.retain(|known| known.id != id);
        self.write_draft(
            move |work| work.remove_draft(id),
            cx,
            move |session, cx| {
                session.inform_undoable(t!("compose.deleted"), cx, move |session, cx| {
                    session.keep_draft(draft, false, cx);
                });
            },
        );
    }

    /// Whether the list on screen is the one of the drafts.
    pub fn shows_drafts(&self) -> bool {
        let is_drafts = |role: &FolderRole| *role == FolderRole::Drafts;
        matches!(&self.mail.scope, MailScope::Role { account: None, role } if is_drafts(role))
            && self.mail.query.is_empty()
            && !self.is_messenger()
    }

    /// Every address the user can write from, with its account.
    pub fn own_senders(&self) -> Vec<(&Account, String)> {
        let accounts = self.accounts.iter();
        accounts
            .flat_map(|account| {
                let own = account.own_addresses().into_iter();
                let exact = own.filter_map(|pattern| match pattern {
                    AddressPattern::Exact(address) => Some((account, address)),
                    _ => None,
                });
                exact.collect::<Vec<_>>()
            })
            .collect()
    }

    /// The account behind an own address.
    pub fn account_with(&self, address: &str) -> Option<AccountId> {
        let is_it = |own: &str| own.eq_ignore_ascii_case(address);
        let mut senders = self.own_senders().into_iter();
        senders
            .find(|(_, own)| is_it(own))
            .map(|(account, _)| account.id.clone())
    }

    /// The address a new message to somebody leaves from: the one last used
    /// with them, else the one of the open mailbox, else the main one.
    pub fn sender_for(&self, recipient: Option<&str>) -> String {
        let used = recipient.and_then(|email| {
            let mut people = self.writing.people.iter();
            let person = people.find(|person| {
                person.written_from.is_some() && person.email.eq_ignore_ascii_case(email)
            });
            person.and_then(|person| person.written_from.as_ref())
        });
        let used = used.map(|(_, address)| address.clone());
        let open = || self.account(self.mail.account_filter.as_ref()?);
        let main = || self.settings.writing.main_address.clone();
        used.filter(|address| self.account_with(address).is_some())
            .or_else(|| open().map(|account| account.address.clone()))
            .or_else(|| main().filter(|address| self.account_with(address).is_some()))
            .or_else(|| self.accounts.first().map(|account| account.address.clone()))
            .unwrap_or_default()
    }
}
