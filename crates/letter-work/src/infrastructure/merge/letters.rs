//! Drafts and sent mail. What waited to go out is among the drafts already.

use letter_core::{AccountId, Address};
use letter_mail::SendPlan;
use rusqlite::Connection;

use super::{
    AddedWork,
    rows::{Rows, number_new},
};
use crate::{
    error::WorkError,
    infrastructure::{columns::Json, outbox::plan_from},
};

/// Neither a draft that stands here with the same words and files nor a letter
/// that this computer has in its own outbox. A draft that was thrown away here
/// counts as well, but not against a letter that was to go out.
const IS_NEW: &str = "NOT EXISTS (SELECT 1 FROM main.drafts m
        WHERE m.subject = s.subject AND m.body = s.body AND m.account = s.account
            AND m.to_whom = s.to_whom AND m.cc = s.cc AND m.bcc = s.bcc
            AND m.html IS s.html AND m.answers IS s.answers
            AND m.original_kind IS s.original_kind AND m.original_name IS s.original_name
            AND m.original_intro IS s.original_intro AND m.original_text IS s.original_text
            AND m.original_html IS s.original_html
            AND (m.discarded_at IS NULL
                OR s.id NOT IN (SELECT draft FROM stage.queued))
            AND (SELECT COUNT(*) FROM main.draft_files WHERE draft = m.id)
                = (SELECT COUNT(*) FROM stage.draft_files WHERE draft = s.id)
            AND NOT EXISTS (
                SELECT role, name, data FROM stage.draft_files WHERE draft = s.id
                EXCEPT SELECT role, name, data FROM main.draft_files WHERE draft = m.id))
    AND NOT EXISTS (SELECT 1 FROM stage.queued q JOIN main.outbox o ON o.rfc_id = q.rfc_id
        WHERE q.draft = s.id)";

/// A letter that waited to go out on the other computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedLetter {
    pub account: AccountId,
    pub subject: String,
    pub recipients: Vec<Address>,
    /// The server may have it already, so sending it again may bring it twice.
    pub may_be_out: bool,
    /// When it was to go out, "Send later". The draft does not know it.
    pub plan: Option<SendPlan>,
}

pub(super) fn merge_letters(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    added.drafts = number_new(work, "drafts", IS_NEW)?;
    Rows {
        table: "drafts",
        changed: &[("id", "n.new")],
        from: "JOIN temp.numbers n ON n.kind = 'drafts' AND n.old = s.id WHERE 1 ORDER BY n.new",
        conflict: "",
    }
    .add(work, [])?;
    for table in ["draft_files", "draft_copies"] {
        Rows {
            table,
            changed: &[("draft", "n.new")],
            from: "JOIN temp.numbers n ON n.kind = 'drafts' AND n.old = s.draft WHERE 1",
            // The copy on the server belongs to the draft that knew it first.
            conflict: "ON CONFLICT DO NOTHING",
        }
        .add(work, [])?;
    }
    added.queued = queued(work)?;
    added.sent = Rows {
        table: "outbox",
        changed: &[(
            "answers_case",
            "(SELECT new FROM temp.numbers WHERE kind = 'cases' AND old = s.answers_case)",
        )],
        from: "WHERE s.state = 'sent' ORDER BY s.id",
        conflict: "ON CONFLICT DO NOTHING",
    }
    .add(work, [])?;
    Ok(())
}

fn queued(work: &Connection) -> Result<Vec<QueuedLetter>, WorkError> {
    let mut statement = work.prepare(
        "SELECT account, subject, to_whom, cc, bcc, may_be_out, planned_at, planned_zone
         FROM stage.drafts d
         JOIN stage.queued q ON q.draft = d.id
         JOIN temp.numbers n ON n.kind = 'drafts' AND n.old = d.id
         ORDER BY d.changed_at, d.id",
    )?;
    let letters = statement.query_map([], |row| {
        let mut recipients = Vec::new();
        for column in ["to_whom", "cc", "bcc"] {
            let Json::<Vec<Address>>(people) = row.get(column)?;
            recipients.extend(people);
        }
        Ok(QueuedLetter {
            account: AccountId::from_address(&row.get::<_, String>("account")?),
            subject: row.get("subject")?,
            recipients,
            may_be_out: row.get("may_be_out")?,
            plan: plan_from(row)?,
        })
    })?;
    Ok(letters.collect::<Result<_, _>>()?)
}
