//! One line of a collection: an invented mail and what a careful person would
//! say about it.

use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Sample {
    pub id: String,
    pub lang: String,
    pub from: String,
    pub from_name: String,
    pub sender_state: SenderState,
    pub relation: Acquaintance,
    pub bulk: bool,
    pub subject: String,
    /// Empty when the mail has only an HTML version.
    pub text: String,
    #[serde(default)]
    pub html: Option<String>,
    pub expect: Expected,
    pub due: Option<NaiveDate>,
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SenderState {
    Proven,
    Unconfirmed,
    Contradicted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Acquaintance {
    New,
    /// Its organisation wrote before.
    Known,
    /// The user wrote to this address before.
    Person,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expected {
    NeedsMe,
    /// Every place in sight is right, and so is an ordinary one.
    UnclearOk,
    Ordinary,
    Spam,
}

impl Sample {
    /// Programs put these before the subject of an answer. The collections do
    /// not say what a mail answers, so this and an acquaintance have to do.
    const ANSWERS: [&str; 11] = [
        "re:",
        "re[",
        "aw:",
        "sv:",
        "odp:",
        "відп:",
        "отв:",
        "automatic reply:",
        "automatická odpověď:",
        "автоответ:",
        "автовідповідь:",
    ];

    pub fn is_answer(&self) -> bool {
        let subject = self.subject.trim().to_lowercase();
        self.relation != Acquaintance::New
            && Self::ANSWERS.iter().any(|start| subject.starts_with(start))
    }

    pub fn domain(&self) -> &str {
        self.from.rsplit('@').next().unwrap_or_default()
    }
}

/// Reads a whole collection. A line that breaks the format is an error with its
/// number, because a mail left out would make every share look better.
pub fn read_all(lines: &str) -> Result<Vec<Sample>, String> {
    lines
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(at, line)| {
            serde_json::from_str(line).map_err(|error| format!("line {}: {error}", at + 1))
        })
        .collect()
}
