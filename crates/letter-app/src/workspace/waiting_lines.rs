//! Offers and questions at the lower edge of the sheet. They come by
//! themselves, so they wait until a page is opened; what is wrong does not.

use crate::{
    session::{Page, Session, presence::PresenceLine},
    updates::has_update_line,
};

#[derive(Default)]
pub(super) struct WaitingLines {
    /// The page they were let in on.
    opened: Option<Opened>,
    question: Option<PresenceLine>,
    has_update: bool,
}

#[derive(PartialEq)]
struct Opened {
    visits: u64,
    page: Page,
    is_reading: bool,
    /// The first start of a page is over once the mail stands on it.
    is_read: bool,
}

impl WaitingLines {
    pub(super) fn follow(&mut self, session: &Session) {
        let opened = Opened {
            visits: session.visits,
            page: session.page,
            is_reading: session.mail.is_reading,
            is_read: session.attention.is_read,
        };
        let question = session.presence_line();
        let has_update = has_update_line(session);
        if self.opened.as_ref() != Some(&opened) {
            self.opened = Some(opened);
            (self.question, self.has_update) = (question, has_update);
            return;
        }
        // What was answered makes room, and nothing takes its place unasked.
        if self.question != question {
            self.question = None;
        }
        self.has_update &= has_update;
    }

    pub(super) fn may_ask(&self, line: &PresenceLine) -> bool {
        let is_at_once = matches!(
            line,
            PresenceLine::AlertsFail(_) | PresenceLine::Unfinished(_)
        );
        is_at_once || self.question.as_ref() == Some(line)
    }

    pub(super) fn may_offer(&self) -> bool {
        self.has_update
    }
}
