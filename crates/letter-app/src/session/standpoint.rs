//! Where the user stands, to come back there after a search, or when letters
//! turned out to be words.

use gpui::Context;
use letter_mail::{MailScope, MessageId};
use letter_settings::MailMode;

use super::{Page, Session};
use crate::mail::ListState;

pub struct Standpoint {
    /// The number of actions so far.
    pub(super) actions: usize,
    page: Page,
    ground: Page,
    mode: MailMode,
    scope: MailScope,
    cursor: Option<MessageId>,
    is_reading: bool,
    list: Option<ListState>,
}

impl Session {
    pub fn standpoint(&self) -> Standpoint {
        Standpoint {
            actions: self.actions_so_far(),
            page: self.page,
            ground: self.ground,
            mode: self.settings.mode,
            scope: self.mail.scope.clone(),
            cursor: self.mail.cursor,
            is_reading: self.mail.is_reading,
            list: self.area::<ListState>().cloned(),
        }
    }

    /// Remembers where a search begins.
    pub fn begin_search(&mut self) {
        if self.mail.before_search.is_none() {
            self.mail.before_search = Some(self.standpoint());
        }
    }

    /// Goes back to the page and the list where the search began.
    pub fn end_search(&mut self, cx: &mut Context<Self>) {
        let before = self.mail.before_search.take();
        self.mail.query.clear();
        if let Some(before) = before {
            self.return_to(&before, cx);
        }
        self.reload(cx);
    }

    /// What was opened, ticked or asked since then is as it was.
    pub(super) fn return_to(&mut self, point: &Standpoint, cx: &mut Context<Self>) {
        self.stop_asking(cx);
        self.stop_choosing_folder(cx);
        self.withdraw_plan(cx);
        if self.settings.mode != point.mode {
            let mode = point.mode;
            self.change_settings(cx, |settings| settings.mode = mode);
        }
        if self.mail.scope != point.scope {
            self.open_scope(point.scope.clone(), cx);
        }
        if (self.ground, self.page) != (point.ground, point.page) {
            self.show(point.ground, cx);
            self.page = point.page;
        }
        if self.mail.is_reading && !point.is_reading {
            self.close_reader(cx);
        }
        self.mail.cursor = point.cursor;
        *self.area_mut() = point.list.clone().unwrap_or_default();
        cx.notify();
    }
}
