use std::collections::HashSet;

use letter_core::{Address, Attendance, CalendarMethod, MeetingNote, MessageContent};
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

const COLUMNS: &str = "n.message, n.method, n.occurrence, n.sequence,
    COALESCE(n.stamp, m.sent_at) AS stamp, n.organiser, n.sender, m.outgoing";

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
                 WHERE n.message = ?1 AND n.method <> 1 ORDER BY n.position LIMIT 1"
            ))?
            .query_row([id.0], |row| {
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
                 WHERE n.uid = ?1 AND m.account = ?2 AND n.message <> ?3 AND m.role <> ?4
                 ORDER BY m.sent_at DESC, n.message DESC LIMIT ?5"
            ))?
            .query_map(
                params![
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
            let is_single = asked.occurrence.is_none() && other.occurrence.is_some();
            if is_single && !single_dates.contains(&other.message) {
                single_dates.push(other.message);
            }
        }
        Ok(Some(Meeting {
            state: asked.state(&invitations),
            own_answer,
            guests,
            single_dates,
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
