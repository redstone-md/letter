//! What goes on for the user and has no place of its own on the screen.

use chrono::Utc;
use rust_i18n::t;

use super::{Session, writing::is_leaving};

pub struct UnderWay {
    pub words: String,
    /// Whether its server has said nothing for a long time. `None` where only
    /// the length of the wait tells.
    pub is_silent: Option<bool>,
}

impl Session {
    /// Drawn where the notices stand. It comes from the state of the work: a
    /// notice ends after some seconds, and the work may not.
    pub fn under_way(&self) -> Option<UnderWay> {
        let now = Utc::now();
        let original = self.mail.downloading.original();
        let is_silent = original.map(|it| it.is_silent);
        if self.writing.is_forwarding() {
            let words = t!("compose.reading_original").into_owned();
            return Some(UnderWay { words, is_silent });
        }
        if self.writing.unsent.iter().any(|it| is_leaving(it, now)) {
            return Some(UnderWay {
                words: t!("notice.sending").into_owned(),
                is_silent: None,
            });
        }
        original.map(|it| UnderWay {
            words: it.words(),
            is_silent,
        })
    }
}

/// What stands still says why.
pub fn not_answered(words: &str) -> String {
    format!("{words} ({})", t!("dry_run.not_read.no_answer"))
}
