//! Answers that were begun and not sent. A look at the settings or at another
//! mail must not cost the user what they wrote.

use std::{collections::HashMap, path::PathBuf};

use gpui::{Context, Entity};
use rust_i18n::t;

use super::AttachmentTray;
use crate::{
    session::Session,
    shared::{phrase::list, ui::TextField},
};

#[derive(PartialEq, Eq, Default)]
struct Answer {
    text: String,
    files: Vec<PathBuf>,
}

/// The field for an answer with its files, and what was written elsewhere.
pub struct Answers {
    pub field: Entity<TextField>,
    pub files: Entity<AttachmentTray>,
    /// By thread or chat, until Letter ends.
    begun: HashMap<String, Answer>,
}

impl Answers {
    pub fn new(field: Entity<TextField>, files: Entity<AttachmentTray>) -> Self {
        Self {
            field,
            files,
            begun: HashMap::new(),
        }
    }

    /// Puts the answer to one thread away and takes out that to the next.
    pub fn turn<T>(
        &mut self,
        from: Option<&str>,
        to: Option<&str>,
        session: &Entity<Session>,
        cx: &mut Context<T>,
    ) {
        let written = Answer {
            text: self.field.read(cx).text().to_owned(),
            files: self.files.read(cx).paths(),
        };
        if let Some(from) = from.filter(|_| written != Answer::default()) {
            self.begun.insert(from.to_owned(), written);
        }
        let next = to.and_then(|to| self.begun.remove(to)).unwrap_or_default();
        let gone = self.fill(&next, cx);
        if !gone.is_empty() {
            let words = t!("compose.files_gone", files = list(&gone)).into_owned();
            session.update(cx, |session, _| session.report(anyhow::anyhow!(words)));
        }
    }

    /// The answer to this thread is out; `open` is the one on screen by now.
    pub fn sent<T>(&mut self, thread: Option<&str>, open: Option<&str>, cx: &mut Context<T>) {
        if thread == open {
            self.fill(&Answer::default(), cx);
        } else if let Some(thread) = thread {
            self.begun.remove(thread);
        }
    }

    fn fill<T>(&self, answer: &Answer, cx: &mut Context<T>) -> Vec<String> {
        self.field
            .update(cx, |field, cx| field.set_text(&answer.text, cx));
        self.files
            .update(cx, |files, cx| files.replace(&answer.files, cx))
    }
}
