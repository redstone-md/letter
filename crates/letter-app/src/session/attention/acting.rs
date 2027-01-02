//! What a single key does to the current item, on every page.

use gpui::Context;
use letter_attention::{MessageKey, Place, ReturnItem};
use letter_mail::{FolderRole, MessageId};
use rust_i18n::t;

use super::super::{
    ModuleOutput, Offer, Page, Session,
    attention_state::{Asking, CaseRow},
};
use crate::{
    app::{
        dispatch::PATIENCE,
        triage::{Command, Wait},
    },
    areas,
    shared::{calendar::in_working_days, web_page::open_page},
};

impl Session {
    /// Closes a case, ends the wait for an answer, or says that one unclear
    /// mail is clear now. Other mail asks for nothing, and saying so must not
    /// change anything.
    pub fn finish_current(&mut self, cx: &mut Context<Self>) {
        self.with_shown_item(cx, |session, item, is_open, cx| {
            match (session.is_unsettled(&item), is_open) {
                (true, true) => session.decide_about(item, Command::Done, cx),
                // What is on the screen now has nothing to do with it.
                (true, false) => session.decide(item, Command::Done, cx),
                (false, true) => {
                    let offer = session.current_message().map(Offer::Archive);
                    session.inform(t!("bar.not_a_case"), cx);
                    session.offer(offer);
                }
                (false, false) => {}
            }
        });
    }

    /// Whether it is an open case, unclear, or waits for an answer or a date.
    pub(super) fn is_unsettled(&self, item: &ReturnItem) -> bool {
        let board = &self.attention.board;
        let is_asked = |key: &MessageKey| board.asked.iter().any(|row| row.key == *key);
        self.open_case(item).is_some()
            || board.later.iter().any(|row| row.item == *item)
            || self.attention.unclear_entry(item).is_some()
            || matches!(item, ReturnItem::Mail(key) if is_asked(key))
    }

    /// Raises the current mail. A case that is open already stays one.
    pub fn raise_current(&mut self, cx: &mut Context<Self>) {
        let item = self.current_item();
        if item.is_some_and(|item| self.open_case(&item).is_some()) {
            return self.inform(t!("bar.is_a_case"), cx);
        }
        self.decide_current(Command::NeedsMe, cx);
    }

    /// The newest mail of each text of the group that a page has under its
    /// cursor.
    pub(super) fn group_on_page(&self) -> Vec<MessageId> {
        areas::of(self.page).map_or_else(Vec::new, |area| area.current_group(self))
    }

    /// Nothing asks about mail like the current one any more. An open case is
    /// in sight anyway, and this key must not take it away: only Done ends it.
    pub fn keep_current_visible(&mut self, cx: &mut Context<Self>) {
        let newest = self.group_on_page().first().copied();
        let item = newest.and_then(|newest| self.item_of(newest));
        let Some(item) = item.or_else(|| self.current_item()) else {
            return;
        };
        if self.open_case(&item).is_some() {
            return self.inform(t!("bar.case_visible"), cx);
        }
        self.decide_about(item, Command::StayVisible, cx);
    }

    /// Spam, or not spam where the mail stands as spam.
    pub fn judge_current(&mut self, cx: &mut Context<Self>) {
        let command = if self.is_among_spam() {
            Command::NotSpam
        } else {
            Command::Spam
        };
        self.decide_current(command, cx);
    }

    pub fn decide_current(&mut self, command: Command, cx: &mut Context<Self>) {
        if let Some(item) = self.current_item() {
            self.decide_about(item, command, cx);
        }
    }

    /// What the sheet that is open was told, for all it asked about.
    pub fn answer_asking(&mut self, command: Command, cx: &mut Context<Self>) {
        match self.attention.asking.take() {
            Some(Asking::UntilWhenAll(ticked)) => self.decide_together(ticked, &command, cx),
            asking => {
                self.attention.asking = asking;
                self.decide_current(command, cx);
            }
        }
    }

    /// Decides about what is on screen, which then leaves it. A line that
    /// stands for several mails opens instead.
    pub fn decide_about(&mut self, item: ReturnItem, command: Command, cx: &mut Context<Self>) {
        if self.open_group(cx) {
            return;
        }
        self.attention.asking = None;
        let is_move = matches!(command, Command::Spam | Command::NotSpam);
        let listed = self
            .current_message()
            .filter(|_| is_move && self.page == Page::Mail);
        if let Some(id) = listed {
            self.take_off_list(id, cx);
        } else if self.page.is_attention()
            && self.mail.is_reading
            && !matches!(command, Command::ChangeDate(_) | Command::AlwaysForward)
        {
            self.close_reader(cx);
        }
        self.decide_listed(item, command, Vec::from_iter(listed), None, cx);
    }

    /// Asks for a date or a time for what is on screen.
    pub fn ask_about_current(
        &mut self,
        question: fn(ReturnItem) -> Asking,
        cx: &mut Context<Self>,
    ) {
        if self.open_group(cx) {
            return;
        }
        self.with_shown_item(cx, move |session, item, is_open, cx| {
            if is_open {
                session.ask(question(item), cx);
            }
        });
    }

    /// Explains where the current mail stands.
    pub fn explain_current(&mut self, cx: &mut Context<Self>) {
        if self.open_group(cx) {
            return;
        }
        if let Some(item) = self.current_item() {
            self.ask(Asking::Why(item), cx);
        }
    }

    pub fn open_case(&self, item: &ReturnItem) -> Option<&CaseRow> {
        let mut cases = self.attention.board.needs_me.iter();
        cases.find(|case| ReturnItem::Case(case.id) == *item)
    }

    pub fn is_among_spam(&self) -> bool {
        let Some(id) = self.current_message().filter(|_| self.page == Page::Mail) else {
            return false;
        };
        self.lists_spam() || self.is_spam(id)
    }

    /// Whether a mail stands as spam, in whatever list it is shown.
    pub(super) fn is_spam(&self, id: MessageId) -> bool {
        let mail = &self.mail;
        let open = mail.thread.iter().find(|message| message.id == id);
        let listed = mail.rows.message(id);
        let is_aside = |place: Place| place == Place::Spam;
        if open.is_some_and(|mail| is_aside(mail.place))
            || listed.is_some_and(|mail| is_aside(mail.place))
        {
            return true;
        }
        let folder = open
            .map(|message| message.folder)
            .or(listed.map(|message| message.folder));
        mail.folders
            .iter()
            .any(|known| Some(known.id) == folder && known.role == FolderRole::Spam)
    }

    /// Opens the address that the user saved for the other side. Letter never
    /// takes it from a mail.
    pub fn open_panel(&mut self, cx: &mut Context<Self>) {
        if self.shown_item().is_none() {
            return self.inform(t!("bar.no_panel"), cx);
        }
        self.with_shown_item(cx, |session, item, is_open, cx| {
            match session.panel_of(&item).filter(|_| is_open) {
                Some(address) => open_page(&address, cx),
                None if is_open => session.inform(t!("bar.no_panel"), cx),
                None => {}
            }
        });
    }

    pub fn panel_of(&self, item: &ReturnItem) -> Option<String> {
        let later = self.attention.board.later.iter();
        let later = later.filter(|row| &row.item == item);
        let panel = later.filter_map(|row| row.panel.as_ref()).next();
        let panel = panel.or_else(|| self.open_case(item)?.panel.as_ref())?;
        // Nothing but a web page opens with one key.
        panel.starts_with("https://").then(|| panel.clone())
    }

    /// Puts a prepared text into the answer field of a mail that is open.
    pub fn prepare_answer(&mut self, to: MessageId, text: String, cx: &mut Context<Self>) {
        if self.mail.is_reading && self.mail.selected == Some(to) {
            self.module_output = Some(ModuleOutput::Reply(text));
            cx.notify();
        }
    }

    /// Does what the notice proposed.
    pub fn take_offer(&mut self, offer: Offer, cx: &mut Context<Self>) {
        self.dismiss_notice(cx);
        match offer {
            Offer::CloseCase(case) => self.decide(ReturnItem::Case(case), Command::Done, cx),
            Offer::AlwaysForward(item) => self.decide(item, Command::AlwaysForward, cx),
            Offer::Remind(case) => {
                let wait = Wait {
                    until: in_working_days(PATIENCE),
                    until_answer: true,
                    note: String::new(),
                };
                self.decide(ReturnItem::Case(case), Command::Later(wait), cx);
            }
            Offer::Archive(id) => self.move_by_id(id, FolderRole::Archive, cx),
            Offer::SaveFile(id, index) => self.save_file_of(id, index, cx),
            Offer::Search(text) => self.open_command(&text, cx),
        }
    }
}
