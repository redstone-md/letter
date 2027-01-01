//! Opens what a notification spoke of.

use gpui::{AppContext as _, Context};
use letter_attention::{Ledger as _, MessageKey, ReturnItem};
use letter_mail::{MailStore, MessageId};
use letter_work::WorkStore;

use super::{Page, Session};
use crate::app::{presence::Target, triage::Fault};

impl Session {
    /// Shows what a notification spoke of as it is now: a settled case opens as
    /// well, and what is gone leads to the open cases. Its page stands at once.
    /// The mail follows when the store has found it, which may be busy judging.
    pub fn open_target(&mut self, target: &Target, cx: &mut Context<Self>) {
        self.presence.seeking = None;
        let item = match target {
            Target::Accounts => return self.show(Page::Accounts, cx),
            Target::Now => return self.go_to(Page::Now, cx),
            Target::Case(id) => ReturnItem::Case(*id),
            Target::Mail(key) => match self.attention.case_of(key) {
                Some(case) => ReturnItem::Case(case.id),
                None => ReturnItem::Mail(key.clone()),
            },
        };
        // The page below the mail shall be the one it stands on.
        let is_unclear = self.attention.unclear_entry(&item).is_some();
        let page = if is_unclear { Page::Unclear } else { Page::Now };
        self.go_to(page, cx);
        let (store, work) = (self.services.store.clone(), self.services.work.clone());
        let target = target.clone();
        let seeking = cx.background_spawn(async move { newest_of(&target, &store, &work) });
        self.presence.seeking = Some(cx.spawn(async move |this, cx| {
            let found = seeking.await;
            this.update(cx, |session, cx| match found {
                Ok(Some(message)) => {
                    // Who went on meanwhile is not called back. A closed window
                    // that opens for it is a visit too, so those do not tell.
                    if session.page == page && !session.mail.is_reading {
                        session.attention.cursor = Some(item);
                        session.open_message(message, cx);
                    }
                }
                Ok(None) => {}
                Err(fault) => {
                    session.report(fault);
                    cx.notify();
                }
            })
            .ok();
        }));
    }
}

/// The newest mail of a target that is still here. Blocks on the stores.
fn newest_of(
    target: &Target,
    store: &MailStore,
    work: &WorkStore,
) -> Result<Option<MessageId>, Fault> {
    let keys: Vec<MessageKey> = match target {
        Target::Accounts | Target::Now => Vec::new(),
        Target::Mail(key) => vec![key.clone()],
        Target::Case(id) => work.case(*id)?.map_or_else(Vec::new, |case| case.messages),
    };
    for key in keys.iter().rev() {
        if let Some(id) = store.ids_of(key)?.first() {
            return Ok(Some(*id));
        }
    }
    Ok(None)
}
