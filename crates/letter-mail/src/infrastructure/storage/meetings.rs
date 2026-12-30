use std::collections::HashSet;

use letter_core::{
    Address, Attendance, CalendarMethod, FactRecord, MeetingNote, MessageContent, Standing,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{MailStore, contents::content_of, rows::role_code};
use crate::domain::{
    error::MailError,
    folder::FolderRole,
    meeting::{Meeting, MeetingVersion},
    message::MessageId,
};

/// So many messages about one meeting are looked at, the newest first.
const MAX_VERSIONS: i64 = 500;

/// `?1` is the kind of the line with the standing. It lies with one of the copies
/// of a message and counts for all.
const COLUMNS: &str = "n.message, n.method, n.occurrence, n.sequence,
    COALESCE(n.stamp, m.sent_at) AS stamp, n.organiser, n.sender, m.outgoing,
    (SELECT f.value FROM messages c JOIN facts f ON f.message = c.id
     WHERE c.account = m.account AND c.stamp = m.stamp AND f.kind = ?1 LIMIT 1) AS standing";

impl MailStore {
    /// What the mail of the account says about the meeting that a message
    /// invites to or cancels. `None` for any other message.
    ///
    /// A message with several meetings is taken by the first one.
    pub fn meeting(&self, id: MessageId) -> Result<Option<Meeting>, MailError> {
        let connection = self.reader();
        let asked = connection
            .prepare_cached(&format!(
                "SELECT {COLUMNS}, n.uid, m.account FROM meetings n
                 JOIN messages m ON m.id = n.message
                 WHERE n.message = ?2 AND n.method <> 1 ORDER BY n.position LIMIT 1"
            ))?
            .query_row(params![FactRecord::STANDING, id.0], |row| {
                let uid: String = row.get("uid")?;
                Ok((version(row)?, uid, row.get::<_, i64>("account")?))
            })
            .optional()?;
        let Some((asked, uid, account)) = asked else {
            return Ok(None);
        };
        let versions: Vec<MeetingVersion> = connection
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM meetings n JOIN messages m ON m.id = n.message
                 WHERE n.uid = ?2 AND m.account = ?3 AND n.message <> ?4 AND m.role <> ?5
                 ORDER BY m.sent_at DESC, n.message DESC LIMIT ?6"
            ))?
            .query_map(
                params![
                    FactRecord::STANDING,
                    uid,
                    account,
                    id.0,
                    role_code(FolderRole::Spam),
                    MAX_VERSIONS
                ],
                version,
            )?
            .collect::<Result<_, _>>()?;
        let (answers, invitations): (Vec<_>, Vec<_>) = versions
            .into_iter()
            .partition(|version| version.method == CalendarMethod::Reply);
        let (own_answer, guests) = answers_in(&connection, &uid, &asked, &answers)?;
        let mut single_dates: Vec<MessageId> = Vec::new();
        for other in &invitations {
            if asked.has_date(other) && !single_dates.contains(&other.message) {
                single_dates.push(other.message);
            }
        }
        Ok(Some(Meeting {
            state: asked.state(&invitations),
            own_answer,
            guests,
            single_dates,
            standing: asked.standing,
            disputes: asked.disputes(&invitations).map(|other| other.message),
            claims: asked
                .claims(&invitations)
                .map(|other| other.message)
                .collect(),
        }))
    }
}

type Answers = (Option<Attendance>, Vec<(Address, Attendance)>);

/// `answers` are sorted, the newest first.
fn answers_in(
    connection: &Connection,
    uid: &str,
    asked: &MeetingVersion,
    answers: &[MeetingVersion],
) -> rusqlite::Result<Answers> {
    let mut own = None;
    let mut guests = Vec::new();
    let mut heard = HashSet::new();
    for answer in answers.iter().filter(|answer| answer.answers(asked)) {
        let content = content_of(connection, answer.message.0)?.unwrap_or_default();
        let notes = content.meetings.into_iter().filter(|note| {
            note.uid == uid
                && note.occurrence == asked.occurrence
                && note.method == CalendarMethod::Reply
        });
        for (person, attendance) in notes.flat_map(|note| note.answers) {
            if answer.is_own {
                own.get_or_insert(attendance);
                continue;
            }
            // Nobody answers for somebody else.
            let email = person.email.to_lowercase();
            if email == answer.sender && heard.insert(email) {
                guests.push((person, attendance));
            }
        }
    }
    Ok((own, guests))
}

fn version(row: &Row<'_>) -> rusqlite::Result<MeetingVersion> {
    Ok(MeetingVersion {
        message: MessageId(row.get("message")?),
        method: match row.get("method")? {
            0 => CalendarMethod::Request,
            1 => CalendarMethod::Reply,
            _ => CalendarMethod::Cancel,
        },
        occurrence: row.get("occurrence")?,
        sequence: row.get("sequence")?,
        stamp: row.get("stamp")?,
        organiser: row.get("organiser")?,
        sender: row.get("sender")?,
        is_own: row.get("outgoing")?,
        // A message that was not analysed yet proves nothing.
        standing: row
            .get::<_, Option<String>>("standing")?
            .and_then(|word| Standing::from_word(&word))
            .unwrap_or(Standing::NotConfirmed),
    })
}

pub(super) fn note_meetings(
    connection: &Connection,
    message: i64,
    content: &MessageContent,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached("DELETE FROM meetings WHERE message = ?1")?
        .execute([message])?;
    let earlier: Vec<MeetingNote>;
    let notes = if content.meetings.is_empty() {
        earlier = content.calendar.iter().map(MeetingNote::from).collect();
        &earlier
    } else {
        &content.meetings
    };
    if notes.is_empty() {
        return Ok(());
    }
    let sender = content.sender().email.to_lowercase();
    let mut insert = connection.prepare_cached(
        "INSERT INTO meetings
             (message, position, uid, occurrence, sequence, stamp, method, organiser, sender)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    for (position, note) in notes.iter().enumerate() {
        let method = match note.method {
            CalendarMethod::Request => 0,
            CalendarMethod::Reply => 1,
            CalendarMethod::Cancel => 2,
            CalendarMethod::Other => continue,
        };
        if note.uid.is_empty() {
            continue;
        }
        insert.execute(params![
            message,
            position as i64,
            note.uid,
            note.occurrence,
            note.sequence,
            note.written_at.map(|at| at.timestamp()),
            method,
            note.organiser,
            sender,
        ])?;
    }
    Ok(())
}
