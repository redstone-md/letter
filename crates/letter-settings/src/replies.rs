//! Saved replies: texts the user writes again and again.

mod blanks;
mod book;

use std::path::PathBuf;

use letter_core::{Address, is_invisible};
use serde::{Deserialize, Serialize};

pub use blanks::{Blank, BlankKind, blanks_in, next_blank};
pub use book::{ReplyBook, ReplyError};

/// A text with a name. In `text` and `subject` stand blanks: `{name}` for the
/// recipient and `{ask: which day?}` for something the user fills in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SavedReply {
    /// What the user looks for. No two replies have the same, whatever the case.
    pub name: String,
    /// The code of its language, such as `en`. Empty when it is not known.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// Only for a letter without a subject.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub text: String,
    /// Where the attachments are on this computer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<PathBuf>,
}

/// A saved reply as it goes into a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilledReply {
    pub subject: Option<String>,
    /// `blanks_in` finds what is still open in it.
    pub text: String,
    pub files: Vec<PathBuf>,
}

impl SavedReply {
    /// Writes the name of the recipient into `{name}`. Without a name, and with
    /// several recipients, the blank stays. Only the user fills `{ask: ...}`.
    pub fn filled(&self, recipients: &[Address]) -> FilledReply {
        let name = match recipients {
            [one] => name_of(one),
            _ => None,
        };
        let fill = |text: &str| match &name {
            Some(name) => with_name(text, name),
            None => text.to_owned(),
        };
        FilledReply {
            subject: self.subject.as_deref().map(fill),
            text: fill(&self.text),
            files: self.files.clone(),
        }
    }

    /// Files that are not where they were. They are named, and the others go
    /// along.
    pub fn missing_files(&self) -> Vec<PathBuf> {
        let files = self.files.iter();
        files.filter(|file| !file.is_file()).cloned().collect()
    }
}

/// `None` when only the address is known. A name comes from the mail of others:
/// it may bring no blank of its own along.
fn name_of(person: &Address) -> Option<String> {
    let is_kept =
        |sign: &char| !(matches!(sign, '{' | '}') || sign.is_control() || is_invisible(*sign));
    let name: String = person.name.chars().filter(is_kept).collect();
    let name = name.trim();
    (!name.is_empty() && !name.contains('@')).then(|| name.to_owned())
}

fn with_name(text: &str, name: &str) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut end = 0;
    for blank in blanks_in(text) {
        if blank.kind == BlankKind::Name {
            filled.push_str(&text[end..blank.range.start]);
            filled.push_str(name);
            end = blank.range.end;
        }
    }
    filled.push_str(&text[end..]);
    filled
}
