//! One line of a stream: a sample with the moment, the mailbox and the thread
//! it came in.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::Fault;
use crate::sample::Sample;

pub struct Letter {
    pub sample: Sample,
    pub at: DateTime<Utc>,
    pub account: String,
    pub to: String,
    pub message_id: String,
    pub in_reply_to: Option<String>,
    /// Mails that were made from one pattern share it.
    pub template: String,
    /// Must never be missed.
    pub is_vital: bool,
    /// The user wrote it.
    pub is_outgoing: bool,
}

impl Letter {
    /// Half A is there to learn from. All mail of one pattern is in one half,
    /// so that no rule is measured with the words it was written for.
    pub fn may_be_shown(&self) -> bool {
        Sha256::digest(self.template.as_bytes())[0].is_multiple_of(2)
    }
}

/// Reads a stream and puts it in the order of time.
pub fn read_all(lines: &str) -> Result<Vec<Letter>, Fault> {
    let mut letters = Vec::new();
    for (at, line) in lines.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let letter = read(line).map_err(|error| format!("line {}: {error}", at + 1))?;
        letters.push(letter);
    }
    letters.sort_by_key(|letter| letter.at);
    Ok(letters)
}

fn read(line: &str) -> Result<Letter, Fault> {
    let mut value: Value = serde_json::from_str(line)?;
    let text = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
    let needed = |name: &str| text(name).ok_or_else(|| format!("no {name}"));
    let way = text("direction").or_else(|| text("dir"));
    let is_outgoing = match way.as_deref() {
        Some("in" | "received") => false,
        Some("out" | "sent") => true,
        other => return Err(format!("unknown direction {other:?}").into()),
    };
    let at = DateTime::parse_from_rfc3339(&needed("date")?)?.to_utc();
    let (account, to) = (needed("account")?, needed("to")?);
    let message_id = bare(&needed("message_id")?);
    // A conversation has no pattern and is one of its own.
    let template = text("template").or_else(|| text("thread"));
    let template = template.unwrap_or_else(|| message_id.clone());
    let in_reply_to = text("in_reply_to").map(|id| bare(&id));
    let is_vital = value["vital"].as_bool().unwrap_or(false);
    if is_outgoing {
        // The streams do not judge mail of the user, and nobody reads this.
        value["sender_state"] = "proven".into();
        value["relation"] = "person".into();
        value["expect"] = "ordinary".into();
        value["why"] = "mail of the user".into();
    }
    Ok(Letter {
        sample: serde_json::from_value(value)?,
        at,
        account,
        to,
        message_id,
        in_reply_to,
        template,
        is_vital,
        is_outgoing,
    })
}

fn bare(id: &str) -> String {
    id.trim().trim_matches(['<', '>']).to_owned()
}
