//! The workers that carry to the servers what the user did, and what they tell.

use chrono::{DateTime, Utc};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::Context;
use letter_accounts::AccountId;
use rust_i18n::t;

use super::{Session, writing::words_of_refusal};
use crate::app::{
    dispatch::{Couriers, DispatchEvent, Roads},
    triage::Errand,
};

impl Session {
    /// Accounts get theirs together with their synchronisation.
    pub(super) fn start_couriers(&mut self) -> UnboundedReceiver<DispatchEvent> {
        let (events, inbox) = unbounded();
        let services = &self.services;
        let roads = if services.is_online {
            Roads::Servers {
                accounts: services.accounts.clone(),
                credentials: services.credentials.clone(),
            }
        } else {
            Roads::Nowhere {
                store: services.store.clone(),
                work: services.work.clone(),
            }
        };
        let runtime = services.runtime.handle().clone();
        let dispatch = services.dispatch.clone();
        self.couriers = Some(Couriers::new(dispatch, roads, events, runtime));
        inbox
    }

    pub(crate) fn hear_dispatch(&mut self, event: DispatchEvent, cx: &mut Context<Self>) {
        match event {
            DispatchEvent::Stepped(account) => {
                self.note_halt(account, None);
                self.look_at_running(cx);
            }
            DispatchEvent::Halted(account, halt) => {
                self.note_halt(account, halt);
                self.look_at_running(cx);
            }
            DispatchEvent::Carried(refusals) => {
                self.has_dispatch_failed = false;
                self.look_at_running(cx);
                if refusals.is_empty() {
                    return;
                }
                let words: Vec<_> = refusals.iter().map(words_of_refusal).collect();
                let refused = refusals.iter().map(|refusal| refusal.job).collect();
                self.tell_of_refused(words.join(" "), refused, cx);
                self.reload(cx);
                self.reload_board(cx);
            }
            DispatchEvent::Posted { unsent, sent } => {
                self.has_dispatch_failed = false;
                self.note_unsent(unsent, cx);
                if sent.is_empty() {
                    return;
                }
                let has_new = sent.iter().any(|letter| letter.is_new);
                for letter in sent {
                    if letter.is_new {
                        self.call_for_drafts(&letter.account);
                        // Some servers file the sent message themselves.
                        self.synchronize_account(&letter.account);
                    }
                    if letter.is_open {
                        let words = t!("outbox.out_and_open", subject = letter.subject);
                        self.tell(words, cx);
                    }
                    self.follow_up(&letter, cx);
                }
                if has_new {
                    self.send_for(Errand::CatchUp);
                    self.reload(cx);
                }
            }
            DispatchEvent::Newsletters(wishes) => self.note_wishes(wishes, cx),
            DispatchEvent::Drafts(news) => self.tell_of_drafts(news, cx),
            // Said once at the start.
            DispatchEvent::Failed(_) if self.services.work.needed_program().is_some() => {}
            // Every round would say it again.
            DispatchEvent::Failed(error) => {
                if !std::mem::replace(&mut self.has_dispatch_failed, true) {
                    self.report(error);
                    cx.notify();
                }
            }
        }
    }

    /// A letter is due at this moment.
    pub(super) fn call_for_letters(&self, at: DateTime<Utc>) {
        if let Some(couriers) = &self.couriers {
            couriers.call_for_letters(at);
        }
    }

    /// A wish to leave a newsletter is due, or all of them were changed.
    pub(super) fn call_for_newsletters(&self) {
        if let Some(couriers) = &self.couriers {
            couriers.call_for_newsletters();
        }
    }

    /// Marks and moves of this account are waiting.
    pub fn call_for_jobs(&self, account: &AccountId) {
        if let Some(couriers) = &self.couriers {
            couriers.call_for_jobs(account);
        }
    }
}
