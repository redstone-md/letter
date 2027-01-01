//! Repairs mail that an earlier version stored with wrong letters. Only this
//! mail is read again; all other stays as it is.

use letter_core::MessageContent;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    contents::{content_of, save_envelope},
    later_parts::AN_EARLIER_RULE,
    messages::sender_number_of,
    search::{Indexed, index_message},
    sources::fill,
};
use crate::{
    domain::{
        error::MailError,
        message::{IncomingMessage, MessageId, ReadStage},
    },
    infrastructure::parsing::{
        MimeParser,
        misread::{is_misread, reread},
    },
};

/// So many messages are looked through in one step.
const AT_ONCE: usize = 200;

/// A message whose letters were not looked at yet.
struct Unproven {
    id: i64,
    stage: ReadStage,
    subject: String,
    name: String,
}

impl MailStore {
    /// Looks through some mail of earlier versions. A subject and the name of a
    /// sender are guessed at once, when their letters can still be told, and
    /// taken from the mail itself as soon as that is read again. A
    /// text is read again from its source: from the one that is kept here, by the
    /// next synchronisation when it is recent, and otherwise when it is opened.
    /// Returns whether there may be more.
    pub fn check_letters(&self) -> Result<bool, MailError> {
        let unproven: Vec<Unproven> = self
            .reader()
            .prepare_cached(
                "SELECT m.id, m.stage, m.subject, s.name FROM unproven_letters u
                 CROSS JOIN messages m ON m.id = u.message CROSS JOIN senders s ON s.id = m.sender
                 WHERE u.is_wrong = 0 ORDER BY u.message DESC LIMIT ?1",
            )?
            .query_map([AT_ONCE as i64], |row| {
                Ok(Unproven {
                    id: row.get(0)?,
                    stage: ReadStage::from_code(row.get(1)?),
                    subject: row.get(2)?,
                    name: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        if unproven.is_empty() {
            return Ok(false);
        }
        let mut wrong = Vec::new();
        for message in &unproven {
            let is_wrong = |text: &String| is_misread(text);
            let content = content_of(&self.reader(), message.id)?.unwrap_or_default();
            if texts_of(&content).any(is_wrong) || is_wrong(&message.name) {
                let source = self.kept_source(MessageId(message.id))?;
                let whole =
                    source.and_then(|raw| MimeParser.parse(&raw, None, ReadStage::Complete));
                wrong.push((message, content, whole));
            }
        }
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        for (message, content, whole) in wrong {
            transaction
                .prepare_cached("UPDATE unproven_letters SET is_wrong = 1 WHERE message = ?1")?
                .execute([message.id])?;
            if message.stage > ReadStage::Headers {
                want_again(&transaction, message.id, whole.as_ref())?;
            }
            if whole.is_none() {
                put_right(&transaction, message, content)?;
            }
        }
        for message in &unproven {
            transaction
                .prepare_cached("DELETE FROM unproven_letters WHERE message = ?1 AND is_wrong = 0")?
                .execute([message.id])?;
        }
        transaction.commit()?;
        Ok(true)
    }
}

/// Everything in a message that a person may read.
fn texts_of(content: &MessageContent) -> impl Iterator<Item = &String> {
    let people = content.from.iter().chain(content.recipients());
    let names = people.map(|person| &person.name);
    let texts = content.alternatives.iter().map(|part| &part.text);
    let files = content.attachments.iter().map(|file| &file.name);
    std::iter::once(&content.subject)
        .chain(names)
        .chain(texts)
        .chain(files)
}

/// Has the text read again. Until then it stays readable as it is.
fn want_again(
    connection: &Connection,
    id: i64,
    whole: Option<&IncomingMessage>,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached("UPDATE messages SET stage = ?2 WHERE id = ?1 AND (uid IS NOT NULL OR ?3)")?
        .execute(params![id, ReadStage::Excerpt.code(), whole.is_some()])?;
    if let Some(whole) = whole {
        return fill(connection, MessageId(id), whole, ReadStage::Complete);
    }
    connection
        .prepare_cached(
            "UPDATE folders SET compared_at = NULL
             WHERE id = (SELECT folder FROM messages WHERE id = ?1 AND uid IS NOT NULL)",
        )?
        .execute([id])?;
    Ok(())
}

/// Puts right what lists show, as far as it can be told without the source.
fn put_right(
    connection: &Connection,
    message: &Unproven,
    mut content: MessageContent,
) -> rusqlite::Result<()> {
    let id = message.id;
    if let Some(subject) = reread(&content.subject) {
        content.subject = subject;
    }
    let MessageContent { from, to, cc, .. } = &mut content;
    for person in from.iter_mut().chain(to).chain(cc) {
        if let Some(name) = reread(&person.name) {
            person.name = name;
        }
    }
    let subject = reread(&message.subject).unwrap_or_else(|| message.subject.clone());
    let name = reread(&message.name).unwrap_or_else(|| message.name.clone());
    if subject == message.subject && name == message.name {
        return Ok(());
    }
    rename(connection, id, &subject, &name)?;
    if message.stage > ReadStage::Headers {
        // Its other parts are written with its text.
        return Ok(());
    }
    save_envelope(connection, id, &content)?;
    let account = connection
        .prepare_cached(
            "UPDATE messages SET rule_version = MIN(rule_version, ?2) WHERE id = ?1
             RETURNING account",
        )?
        .query_row(params![id, AN_EARLIER_RULE], |row| row.get(0))?;
    let indexed = Indexed {
        account,
        subject: &subject,
        content: &content,
        body: "",
    };
    index_message(connection, id, &indexed)
}

/// Takes subject and sender from a new reading when nobody has proved the old
/// ones, which may be a guess. Otherwise what was shown from the beginning stays.
pub(super) fn renew_headers(
    connection: &Connection,
    id: MessageId,
    subject: String,
    message: &IncomingMessage,
) -> rusqlite::Result<String> {
    let unproven = connection
        .prepare_cached("DELETE FROM unproven_letters WHERE message = ?1")?
        .execute([id.0])?;
    if unproven == 0 {
        return Ok(subject);
    }
    let subject = message.content.subject.clone();
    rename(connection, id.0, &subject, &message.content.sender().name)?;
    Ok(subject)
}

fn rename(connection: &Connection, id: i64, subject: &str, name: &str) -> rusqlite::Result<()> {
    let known: Option<(String, String)> = connection
        .prepare_cached(
            "SELECT s.email, s.name FROM messages m CROSS JOIN senders s ON s.id = m.sender
             WHERE m.id = ?1",
        )?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((email, old)) = known else {
        return Ok(());
    };
    let sender = sender_number_of(connection, &email, name)?;
    connection
        .prepare_cached("UPDATE messages SET subject = ?2, sender = ?3 WHERE id = ?1")?
        .execute(params![id, subject, sender])?;
    connection
        .prepare_cached(
            "UPDATE chats SET title = ?2
             WHERE id = (SELECT chat FROM messages WHERE id = ?1) AND title = ?3",
        )?
        .execute(params![id, name, old])?;
    Ok(())
}
