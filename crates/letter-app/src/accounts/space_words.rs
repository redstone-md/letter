//! How full a mailbox is, in words.

use gpui::{App, Entity};
use letter_accounts::AccountId;
use letter_mail::{MailboxSpace, SpaceLevel, Usage};
use rust_i18n::t;

use crate::{
    session::{Page, Session},
    shared::{
        plural::grouped,
        size::size,
        ui::{Button, FaultLine},
    },
};

/// The limit that is reached first.
fn nearest(space: &MailboxSpace) -> Option<Usage> {
    let usages = [space.bytes, space.messages].into_iter().flatten();
    usages.max_by_key(|usage| usage.percent())
}

/// For the list of mailboxes, and whether it needs the user. A mailbox with
/// enough room says nothing.
pub(super) fn space_words(session: &Session, id: &AccountId) -> Option<(String, bool)> {
    let space = session.space(id)?;
    let level = space.level();
    let usage = nearest(space)?;
    if level < SpaceLevel::Warning {
        return None;
    }
    let percent = usage.percent();
    let words = if space.bytes == Some(usage) {
        let (used, limit) = (size(usage.used), size(usage.limit));
        t!(
            "health.space",
            percent = percent,
            used = used,
            limit = limit
        )
    } else {
        let (used, limit) = (grouped(usage.used), grouped(usage.limit));
        t!(
            "health.space_messages",
            percent = percent,
            used = used,
            limit = limit
        )
    };
    Some((words.into_owned(), level == SpaceLevel::NearlyFull))
}

/// For Now, once a mailbox soon takes no new mail.
pub fn full_line(session: &Entity<Session>, id: &AccountId, cx: &App) -> Option<FaultLine> {
    let state = session.read(cx);
    let percent = nearest(state.space(id)?)?.percent();
    let address = &state.account(id)?.address;
    let words = if percent >= 100 {
        t!("health.full", account = address)
    } else {
        t!("health.nearly_full", account = address, percent = percent)
    };
    let session = session.clone();
    let button = gpui::SharedString::from(format!("full {address}"));
    let open = Button::new(button, t!("claim.open_accounts"))
        .small()
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.show(Page::Accounts, cx));
        });
    Some(FaultLine::new(words).action(open))
}
