//! From which own address a letter leaves, and whom the user writes with.

use gpui::{AppContext, Context};
use letter_accounts::{Account, AccountId};
use letter_core::AddressPattern;

use crate::session::{Page, Session};

/// People that are offered while a recipient is typed.
const KNOWN_PEOPLE: usize = 5000;

impl Session {
    /// Opens the composer with a new letter.
    pub fn compose(&mut self, cx: &mut Context<Self>) {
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
