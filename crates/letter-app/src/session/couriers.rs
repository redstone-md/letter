//! The workers that carry to the servers what the user did, and what they tell.

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::Context;
use letter_accounts::AccountId;

use super::{
    Session,
    notices::Notice,
    writing::{CaseEnd, words_of_refusal},
};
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

    pub(super) fn hear_dispatch(&mut self, event: DispatchEvent, cx: &mut Context<Self>) {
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
                self.notice = Some(Notice::error(words.join(" ")));
                self.reload(cx);
                self.reload_board(cx);
            }
            DispatchEvent::Posted { unsent, sent } => {
                self.has_dispatch_failed = false;
                self.note_unsent(unsent, cx);
                if sent.is_empty() {
                    return;
                }
                for letter in sent {
                    self.call_for_drafts(&letter.account);
                    // Some servers file the sent message themselves.
                    self.synchronize_account(&letter.account);
                    let end = letter.follow_up.as_deref().and_then(CaseEnd::read);
                    if let Some(end) = end {
                        self.end_case(end, cx);
                    }
                }
                self.send_for(Errand::CatchUp);
                self.reload(cx);
            }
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

    /// Marks and moves of this account are waiting.
    pub fn call_for_jobs(&self, account: &AccountId) {
        if let Some(couriers) = &self.couriers {
            couriers.call_for_jobs(account);
        }
    }
}
