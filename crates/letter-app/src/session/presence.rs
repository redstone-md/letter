//! What the window asks of the part of Letter that works without it.

use gpui::{AppContext as _, Context, Window};
use letter_attention::{Ledger as _, ReturnItem};
use letter_settings::SetupStep;

use super::{Page, Session};
use crate::app::{
    presence::{
        FileTrouble, Target, ToastFault, Way, Wish, Wishes,
        autostart::{self, Autostart},
    },
    triage::{Fault, Unexamined},
};

/// `Session::presence`.
#[derive(Default)]
pub struct PresenceState {
    /// `None` in the demo, which ends with its window and tells nothing.
    pub wishes: Option<Wishes>,
    pub autostart: Autostart,
    /// What became of the last notification, once there was one.
    pub way_of_alerts: Option<Result<Way, ToastFault>>,
    /// The question that comes with the first closing is on the screen.
    pub is_closing: bool,
    /// The settings page shows its part about alerts next.
    pub wants_help: bool,
    /// A real alert was shown at some time.
    has_rung: bool,
    /// Mails that were stored and could not be examined for minutes.
    pub unexamined: Unexamined,
    /// What is wrong with the files and was not said on the desktop yet.
    pub untold: Vec<FileTrouble>,
    pub are_accounts_unknown: bool,
    /// Letter goes on without a window.
    pub(super) has_no_window: bool,
    /// Lists changed that nobody could see.
    pub(super) has_missed: bool,
}

/// One line at the lower edge of Now, one at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresenceLine {
    /// The setting up was left in the middle.
    Unfinished(SetupStep),
    AlertsFail(ToastFault),
    /// "Did you see and hear it?"
    WasItHeard,
    /// "Keep watching for mail?", for those who never close the window.
    KeepWatching,
    /// For everybody who has not taken the tour yet.
    TakeTour,
}

impl Session {
    /// Whether Letter goes on when its window is closed.
    pub fn is_watching_on(&self) -> bool {
        self.settings.notifications.keep_watching == Some(true)
    }

    /// Nobody looks at lists from now on, so they are not read again.
    pub(crate) fn lose_window(&mut self) {
        self.presence.has_no_window = true;
    }

    /// A window opens. Its first frame shows the mail as it is now.
    pub(crate) fn find_window(&mut self, cx: &mut Context<Self>) {
        self.presence.has_no_window = false;
        if std::mem::take(&mut self.presence.has_missed) {
            self.catch_up(cx);
        }
    }

    /// Mail that came and was not examined, or could not even be stored.
    pub fn unexamined(&self) -> Unexamined {
        let stored = self.presence.unexamined;
        Unexamined {
            is_disk_full: stored.is_disk_full || self.health.is_disk_full(),
            ..stored
        }
    }

    /// Says it in the window now, and on the desktop at the next look.
    pub(crate) fn tell_trouble(&mut self, trouble: FileTrouble, cx: &mut Context<Self>) {
        self.tell(trouble.words(), cx);
        self.presence.untold.push(trouble);
    }

    pub fn presence_line(&self) -> Option<PresenceLine> {
        let settings = &self.settings.notifications;
        if self.presence.wishes.is_none() || self.accounts.is_empty() || self.presence.is_closing {
            return None;
        }
        if let Some(step) = self.unfinished_step() {
            return Some(PresenceLine::Unfinished(step));
        }
        if let Some(Err(fault)) = &self.presence.way_of_alerts {
            return Some(PresenceLine::AlertsFail(fault.clone()));
        }
        if self.presence.has_rung && !settings.is_checked {
            return Some(PresenceLine::WasItHeard);
        }
        // The first start asks enough already.
        let is_second_start = self.attention.closed_since.is_some();
        if is_second_start && settings.keep_watching.is_none() {
            return Some(PresenceLine::KeepWatching);
        }
        self.wants_word_on_tour().then_some(PresenceLine::TakeTour)
    }

    /// Whether the window may close now. The first time a question comes
    /// before it; who closes again without an answer means it.
    pub fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let is_asked = self.settings.notifications.keep_watching.is_some()
            || self.presence.wishes.is_none()
            || self.accounts.is_empty()
            || self.presence.is_closing;
        self.presence.is_closing = !is_asked;
        cx.notify();
        if !is_asked || self.is_watching_on() || self.presence.wishes.is_none() {
            return is_asked;
        }
        // The window is the end of Letter. Where a letter would go with it, the
        // window stays until the letter is saved or given up.
        let may_end = self.has_all_saved(cx);
        if !may_end {
            self.ask_to_quit();
        }
        may_end
    }

    /// Closes the window by its own button, which the system knows nothing of.
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(cx) {
            window.remove_window();
        }
    }

    pub fn stay_open(&mut self, cx: &mut Context<Self>) {
        self.presence.is_closing = false;
        cx.notify();
    }

    /// One answer sets both switches (section 12).
    pub fn answer_keep_watching(&mut self, on: bool, cx: &mut Context<Self>) {
        self.presence.is_closing = false;
        self.set_keep_watching(on, cx);
        self.set_autostart(on, cx);
    }

    pub fn set_keep_watching(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            settings.notifications.keep_watching = Some(on);
        });
    }

    pub fn set_autostart(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.presence.wishes.is_none() {
            return;
        }
        let setting = cx.background_spawn(async move { autostart::set(on) });
        cx.spawn(async move |this, cx| {
            let state = setting.await;
            this.update(cx, |session, cx| {
                match state {
                    Ok(state) => session.presence.autostart = state,
                    Err(error) => {
                        session.presence.autostart = Autostart::Failed;
                        session.report(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The desktop may have changed it since.
    pub fn read_autostart(&mut self, cx: &mut Context<Self>) {
        if self.presence.wishes.is_none() {
            return;
        }
        let reading = cx.background_spawn(async { autostart::read() });
        cx.spawn(async move |this, cx| {
            let state = reading.await;
            this.update(cx, |session, cx| {
                if session.presence.autostart != state {
                    session.presence.autostart = state;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Ends the program and not only its window. Letters that would be lost are
    /// asked about first.
    pub fn quit(&mut self, cx: &mut Context<Self>) {
        if self.presence.wishes.is_some() {
            self.ask_to_quit();
        } else {
            cx.quit();
        }
    }

    pub fn test_alert(&mut self, cx: &mut Context<Self>) {
        if let Some(wishes) = &self.presence.wishes {
            let _closed = wishes.unbounded_send(Wish::Test);
        }
        cx.notify();
    }

    pub fn confirm_alerts(&mut self, are_heard: bool, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.notifications.is_checked = true);
        if !are_heard {
            self.presence.wants_help = true;
            self.show(Page::Settings, cx);
        }
    }

    pub fn note_way_of_alerts(&mut self, way: Result<Way, ToastFault>, cx: &mut Context<Self>) {
        let way = Some(way);
        if self.presence.way_of_alerts != way {
            self.presence.way_of_alerts = way;
            cx.notify();
        }
    }

    /// What has to be told is known again.
    pub fn forget_blindness(&mut self, cx: &mut Context<Self>) {
        let is_blind = |way: &Result<Way, ToastFault>| matches!(way, Err(ToastFault::Unknown(_)));
        if self
            .presence
            .way_of_alerts
            .take_if(|it| is_blind(it))
            .is_some()
        {
            cx.notify();
        }
    }

    pub fn note_first_alert(&mut self, has_rung: bool, cx: &mut Context<Self>) {
        if self.presence.has_rung != has_rung {
            self.presence.has_rung = has_rung;
            cx.notify();
        }
    }

    /// Shows what a notification spoke of as it is now: a settled case opens as
    /// well, and what is gone leads to the open cases.
    pub fn open_target(&mut self, target: &Target, cx: &mut Context<Self>) {
        let keys = match target {
            Target::Accounts => return self.show(Page::Accounts, cx),
            Target::Now => Vec::new(),
            Target::Mail(key) => vec![key.clone()],
            Target::Case(id) => match self.services.work.case(*id) {
                Ok(case) => case.map(|case| case.messages).unwrap_or_default(),
                Err(error) => {
                    self.report(Fault::from(error));
                    Vec::new()
                }
            },
        };
        let store = &self.services.store;
        let newest = keys
            .iter()
            .rev()
            .find_map(|key| store.ids_of(key).ok()?.first().copied());
        // The page below the mail shall be the one it stands on.
        let item = match target {
            Target::Case(id) => Some(ReturnItem::Case(*id)),
            _ => keys.last().map(|key| match self.attention.case_of(key) {
                Some(case) => ReturnItem::Case(case.id),
                None => ReturnItem::Mail(key.clone()),
            }),
        };
        let unclear = |item: &ReturnItem| self.attention.unclear_entry(item).is_some();
        let is_unclear = item.as_ref().is_some_and(unclear);
        self.go_to(if is_unclear { Page::Unclear } else { Page::Now }, cx);
        if let Some(message) = newest {
            self.attention.cursor = item;
            self.open_message(message, cx);
        }
    }
}
