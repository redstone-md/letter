//! What can be done from a notification without opening the window.

use rust_i18n::t;

use super::{
    plan::{Said, Signal},
    toast::{COPY, DONE, LATER},
    words::Words,
};
use crate::at_hand::FreshCode;

impl Words {
    pub(super) fn buttons(&self, signal: &Signal) -> Vec<(&'static str, String)> {
        let copy = signal.code.as_ref().map(|fresh| {
            // Notifications also stand on a locked screen.
            let label = if self.hides_content {
                t!("alert.copy_code")
            } else {
                t!("alert.copy_this_code", code = fresh.code.shown())
            };
            (COPY, label.into_owned())
        });
        // Nobody can settle a case that has no name.
        let is_case = matches!(signal.said, Said::Case { .. }) && !self.hides_content;
        let done = is_case.then(|| (DONE, t!("alert.done").into_owned()));
        let later = signal.snooze.as_ref();
        let later = later.map(|_| (LATER, t!("alert.later").into_owned()));
        [copy, done, later].into_iter().flatten().collect()
    }

    /// Windows looks for codes in notifications by itself and puts a button
    /// beside them. It publishes no form for that, so the code stands unbroken
    /// and directly behind its name.
    pub(super) fn open_code(&self, fresh: &FreshCode, said: &Said) -> (String, String) {
        let title = t!("alert.this_code", code = fresh.code.copied());
        let who = match said {
            Said::Code { who, .. } => who.clone(),
            _ => String::new(),
        };
        (title.into_owned(), who)
    }
}
