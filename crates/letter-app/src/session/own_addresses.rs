//! What the user chooses for a mailbox: its stamp, addresses and signature.

use gpui::{AppContext, Context, Task};
use letter_accounts::{Account, AccountId, AddressProposal, AddressProposals, arrange};
use letter_mail::{FolderRole, MailScope, MailStore};

use super::{Page, Session};
use crate::app::triage::Errand;

/// Enough to see every address in use, and read in a moment.
const LOOKED_AT: usize = 300;

impl Session {
    /// Changes an account here at once and in its file right after.
    pub fn change_account(
        &mut self,
        id: &AccountId,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Account) + Send + 'static,
    ) {
        let Some(known) = self.accounts.iter_mut().find(|known| &known.id == id) else {
            return;
        };
        let before = known.clone();
        change(known);
        let is_judged_anew = before.own_addresses() != known.own_addresses()
            || before.forwarders != known.forwarders
            || before.checks_signatures != known.checks_signatures;
        self.tell_desk_of_accounts();
        cx.notify();
        if !self.services.is_online {
            if is_judged_anew {
                self.send_for(Errand::Changed(id.clone()));
            }
            return;
        }
        let (accounts, id) = (self.services.accounts.clone(), id.clone());
        let saved_id = id.clone();
        let saving = cx.background_spawn(async move { accounts.update(&saved_id, change) });
        cx.spawn(async move |this, cx| {
            let saved = saving.await;
            this.update(cx, |session, cx| {
                match saved {
                    // Another account may have had the name of its stamp.
                    Ok(Some(stored)) => {
                        let place = session.accounts.iter_mut().find(|it| it.id == stored.id);
                        if let Some(known) = place {
                            *known = stored;
                        }
                        session.tell_desk_of_accounts();
                        if is_judged_anew {
                            session.send_for(Errand::Changed(id));
                        }
                    }
                    Ok(None) => {}
                    Err(error) => session.report(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Moves an account one place up or down.
    pub fn move_account(&mut self, id: &AccountId, is_up: bool, cx: &mut Context<Self>) {
        let mut order: Vec<_> = self.accounts.iter().map(|it| it.id.clone()).collect();
        let Some(place) = order.iter().position(|known| known == id) else {
            return;
        };
        let other = if is_up {
            place.checked_sub(1)
        } else {
            Some(place + 1).filter(|next| *next < order.len())
        };
        if let Some(other) = other {
            order.swap(place, other);
            self.arrange_accounts(order, cx);
        }
    }

    /// Shows the accounts in this order from now on.
    pub fn arrange_accounts(&mut self, order: Vec<AccountId>, cx: &mut Context<Self>) {
        arrange(&mut self.accounts, &order);
        self.tell_desk_of_accounts();
        cx.notify();
        if !self.services.is_online {
            return;
        }
        let accounts = self.services.accounts.clone();
        let saving = cx.background_spawn(async move { accounts.arrange(&order) });
        cx.spawn(async move |this, cx| {
            if let Err(error) = saving.await {
                this.update(cx, |session, cx| {
                    session.report(error);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Mail is judged for the accounts as they are now.
    pub(super) fn tell_desk_of_accounts(&self) {
        let evidence = &self.services.desk.evidence;
        evidence.set_accounts(self.accounts.clone());
    }

    /// Looks through the newest mail for addresses that are probably the
    /// user's. They count only once confirmed.
    pub fn propose_addresses(
        &self,
        id: &AccountId,
        cx: &Context<Self>,
    ) -> Task<anyhow::Result<Vec<AddressProposal>>> {
        let store = self.services.store.clone();
        let (accounts, id) = (self.accounts.clone(), id.clone());
        cx.background_spawn(async move {
            let seen = observe(&store, &id)?;
            let account = accounts.iter().find(|account| account.id == id);
            Ok(account.map_or_else(Vec::new, |account| seen.for_account(account, &accounts)))
        })
    }

    /// Lets the user sign in again: in the browser, or with the form filled
    /// except for the password.
    pub fn repair_account(&mut self, account: &Account, cx: &mut Context<Self>) {
        if account.sign_in.is_password() {
            self.repairing = Some(account.clone());
            return self.show(Page::AddAccount, cx);
        }
        let (name, address) = (account.name.clone(), account.address.clone());
        self.sign_in_with(account.sign_in, name, address, cx, |_, _| {});
    }
}

fn observe(store: &MailStore, id: &AccountId) -> anyhow::Result<AddressProposals> {
    let mut seen = AddressProposals::default();
    for role in [FolderRole::Inbox, FolderRole::Sent] {
        let scope = MailScope::Role {
            account: Some(id.clone()),
            role,
        };
        for row in store.list(&scope, LOOKED_AT)? {
            let content = store.pending(row.id)?.content;
            if role == FolderRole::Sent {
                seen.observe_sent(&content);
            } else {
                seen.observe_received(&content);
            }
        }
    }
    Ok(seen)
}
