//! The note of what connected programs read.

use std::sync::Arc;

use chrono::Local;
use letter_core::{AccessDay, AccessLog, AccessUse, PortError, is_invisible};
use rmcp::{RoleServer, service::RequestContext};

/// Characters of a program's name that the journal keeps.
const NAME: usize = 60;

/// For the server without a choice, which was never noted.
pub(super) struct NoJournal;

impl AccessLog for NoJournal {
    fn note(&self, _: &str, _: chrono::NaiveDate, _: &AccessUse) -> Result<(), PortError> {
        Ok(())
    }

    fn since(&self, _: chrono::NaiveDate) -> Result<Vec<AccessDay>, PortError> {
        Ok(Vec::new())
    }
}

#[derive(Clone)]
pub(super) struct Journal(pub Arc<dyn AccessLog>);

impl Journal {
    /// Notes the answer before it goes out. The day is the one on the user's
    /// clock, as in the rest of the journal.
    pub fn note(
        &self,
        context: &RequestContext<RoleServer>,
        used: &AccessUse,
    ) -> Result<(), PortError> {
        let program = context
            .client_info()
            .map(|client| tidy(&client.name))
            .unwrap_or_default();
        self.0.note(&program, Local::now().date_naive(), used)
    }
}

/// One short line without control and invisible characters, whatever the program sent. Empty
/// when it has no name.
fn tidy(name: &str) -> String {
    let visible: String = name.chars().filter(|sign| !is_invisible(*sign)).collect();
    let words: Vec<&str> = visible
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let line: String = words.join(" ").chars().take(NAME).collect();
    line.trim_end().to_owned()
}
