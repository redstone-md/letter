//! From which own address a letter leaves, and whom the user writes with.

use gpui::{AppContext, Context};
use letter_accounts::{Account, AccountId};
use letter_core::{Address, AddressPattern, fold};

use crate::session::{Page, Session};

/// People that are offered while a recipient is typed.
const KNOWN_PEOPLE: usize = 5000;

impl Session {
    /// Opens the composer with a new letter.
    pub fn compose(&mut self, cx: &mut Context<Self>) {
        self.writing.adopting = None;
        self.show(Page::Compose, cx);
        self.read_people(cx);
    }

    pub(super) fn read_people(&self, cx: &mut Context<Self>) {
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
        let is_main = |account: &&Account| account.address.eq_ignore_ascii_case(address);
        let accounts = || self.accounts.iter();
        // An address of a whole domain may be written from as well.
        let found = accounts()
            .find(is_main)
            .or_else(|| accounts().find(|account| account.is_own(address)));
        found.map(|account| account.id.clone())
    }

    /// How an own address stands in a letter. `None` for the main address, which
    /// needs no word.
    pub fn identity(&self, account: &Account, address: &str) -> Option<Address> {
        let is_main = account.address.eq_ignore_ascii_case(address);
        let own = account.identity_of(address).filter(|_| !is_main)?;
        Some(Address::new(own.name, own.email))
    }

    /// The signature of an own address, empty without one.
    pub fn signature_of(&self, address: &str) -> String {
        let account = self.account_with(address);
        let account = account.and_then(|id| self.account(&id));
        let own = account.and_then(|account| account.identity_of(address));
        own.map(|own| own.signature).unwrap_or_default()
    }

    /// Own addresses for a recipient that is typed, name or address. Whoever
    /// has several mailboxes writes to them too.
    pub fn own_like(&self, typed: &str) -> Vec<Address> {
        let typed = fold(typed);
        let own = self.own_senders().into_iter();
        let own = own.map(|(account, address)| {
            let identity = account.identity_of(&address);
            let name = identity.map(|own| own.name).unwrap_or_default();
            let name = if name.is_empty() {
                account.name.clone()
            } else {
                name
            };
            Address::new(name, address)
        });
        own.filter(|own| {
            own.email.to_lowercase().starts_with(&*typed)
                || fold(&own.name).starts_with(&*typed)
                || own
                    .email
                    .rsplit_once('@')
                    .is_some_and(|(_, domain)| domain.to_lowercase().starts_with(&*typed))
        })
        .collect()
    }

    /// The own address that the user last wrote to somebody from.
    pub fn used_with(&self, email: &str) -> Option<String> {
        let mut people = self.writing.people.iter();
        let person = people.find(|person| {
            person.written_from.is_some() && person.email.eq_ignore_ascii_case(email)
        });
        let (_, address) = person?.written_from.as_ref()?;
        self.account_with(address)?;
        Some(address.clone())
    }

    /// The address a new message to somebody leaves from: the one last used
    /// with them, else the one of the open mailbox, else the main one.
    pub fn sender_for(&self, recipient: Option<&str>) -> String {
        let used = recipient.and_then(|email| self.used_with(email));
        let open = || self.account(self.mail.account_filter.as_ref()?);
        let main = || self.settings.writing.main_address.clone();
        used.or_else(|| open().map(|account| account.address.clone()))
            .or_else(|| main().filter(|address| self.account_with(address).is_some()))
            .or_else(|| self.accounts.first().map(|account| account.address.clone()))
            .unwrap_or_default()
    }
}
