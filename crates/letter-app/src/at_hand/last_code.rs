//! "Copy the last code", from wherever the user is.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{ClipboardItem, Context};
use letter_attention::{ContentMark, Place, Standing, read_records};
use letter_mail::{MailStore, MessageId};
use rust_i18n::t;

use super::{AtHand, FreshCode, copy_code};
use crate::session::Session;

/// No code lives longer.
const LOOKED_BACK: TimeDelta = TimeDelta::hours(24);
/// Mails that are looked at together. The code is mostly in the first one.
const AT_ONCE: usize = 50;

impl Session {
    pub(super) fn copy_last_code(&mut self, cx: &mut Context<Self>) {
        let store = self.services.store.clone();
        let work = async move { last_code(&store, Utc::now()) };
        self.run(work, cx, |session, code, cx| {
            if let Some(code) = code.flatten() {
                session.take_code(&code, cx);
            } else {
                session.inform(t!("at_hand.no_code"), cx);
            }
        });
    }

    /// Copies it and says so.
    pub fn take_code(&mut self, fresh: &FreshCode, cx: &mut Context<Self>) {
        copy_code(fresh.code.copied(), cx);
        let code = fresh.code.shown();
        let words = if fresh.is_fresh(Utc::now()) {
            t!("at_hand.copied", code = code)
        } else {
            t!("at_hand.copied_late", code = code)
        };
        self.inform(words, cx);
    }

    pub fn copy_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.inform(t!("command.copied", text = text), cx);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

/// The code that came last and is still good.
fn last_code(store: &MailStore, now: DateTime<Utc>) -> anyhow::Result<Option<FreshCode>> {
    let mut ids: Vec<MessageId> = store
        .arrivals_since(now - LOOKED_BACK)?
        .into_iter()
        .filter(|mail| mail.place != Place::Spam)
        .map(|mail| mail.id)
        .collect();
    ids.reverse();
    for some in ids.chunks(AT_ONCE) {
        let mut records = store.facts_of(some)?;
        for id in some {
            let facts = records.remove(id).and_then(|it| read_records(&it).facts);
            let facts = facts.filter(|facts| {
                facts.sender.standing == Standing::Proven
                    && facts.marks.contains(&ContentMark::Code)
            });
            let Some(facts) = facts else {
                continue;
            };
            if let Some(AtHand::Code(code)) = AtHand::read(store, *id, &facts)?
                && code.is_fresh(now)
            {
                return Ok(Some(code));
            }
        }
    }
    Ok(None)
}
