//! "Copy the last code", from wherever the user is.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{ClipboardItem, Context};
use letter_attention::{ContentMark, Place, Standing, read_records};
use letter_mail::{MailStore, MessageId};
use rust_i18n::t;

use super::{AtHand, FreshCode, clipboard::Stay, copy_code};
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
        let session = cx.weak_entity();
        let fresh = fresh.clone();
        copy_code(fresh.code.copied(), cx, move |stay, cx| {
            let code = fresh.code.shown();
            let words = match stay {
                _ if !fresh.is_fresh(Utc::now()) => t!("at_hand.copied_late", code = code),
                Stay::Minutes => t!("at_hand.copied", code = code),
                Stay::UntilReturn => t!("at_hand.copied_here", code = code),
            };
            let told = session.update(cx, |session, cx| session.inform(words, cx));
            told.ok();
        });
    }

    pub fn copy_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.inform(t!("command.copied", text = text), cx);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

/// The code that came last and is still good.
fn last_code(store: &MailStore, now: DateTime<Utc>) -> anyhow::Result<Option<FreshCode>> {
    let mut mails: Vec<(MessageId, Place)> = store
        .arrivals_since(now - LOOKED_BACK)?
        .into_iter()
        .filter(|mail| mail.place != Place::Spam)
        .map(|mail| (mail.id, mail.place))
        .collect();
    mails.reverse();
    for some in mails.chunks(AT_ONCE) {
        let ids: Vec<_> = some.iter().map(|(id, _)| *id).collect();
        let mut records = store.facts_of(&ids)?;
        for (id, place) in some {
            let facts = records.remove(id).and_then(|it| read_records(&it).facts);
            let facts = facts.filter(|facts| {
                facts.sender.standing == Standing::Proven
                    && facts.marks.contains(&ContentMark::Code)
            });
            let Some(facts) = facts else {
                continue;
            };
            if let Some(AtHand::Code(code)) = AtHand::read(store, *id, *place, &facts)?
                && code.is_fresh(now)
            {
                return Ok(Some(code));
            }
        }
    }
    Ok(None)
}
