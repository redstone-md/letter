//! What goes on for the user and has no place of its own on the screen.

use std::borrow::Cow;

use chrono::Utc;
use rust_i18n::t;

use super::{Session, writing::is_leaving};

impl Session {
    /// Drawn where the notices stand. It comes from the state of the work: a
    /// notice ends after some seconds, and the work may not.
    pub fn under_way(&self) -> Option<Cow<'static, str>> {
        let now = Utc::now();
        if self.writing.is_forwarding() {
            Some(t!("compose.reading_original"))
        } else if self.writing.unsent.iter().any(|it| is_leaving(it, now)) {
            Some(t!("notice.sending"))
        } else if self.mail.downloading.has_original() {
            Some(t!("attachment.downloading"))
        } else {
            None
        }
    }
}
