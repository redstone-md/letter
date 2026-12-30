//! Whether everything can be read later. A value that this program does not
//! know would otherwise break a page long after the import.

use std::{io::Read, net::IpAddr};

use flate2::read::ZlibDecoder;
use letter_attention::{
    Act, AlertCause, AlertSort, AlertState, AnswerWay, ApprovedText, Broken, CaseState, ClosedBy,
    Deadline, DecidedBy, MessageKey, ObjectKind, Quote, Reason, ServiceState, Target, TextPrint,
    Topic,
};
use letter_core::{AccountId, Address, BulkMarks};
use letter_mail::{
    DraftFileRole, Filing, ItemOutcome, JobOrigin, JobState, MailChange, OutgoingState, SendResult,
    StepAction, StepState, UnsubscribeResult, UnsubscribeState,
};
use rusqlite::{
    Connection, Row,
    types::{FromSql, FromSqlError, FromSqlResult, ValueRef},
};

use super::{
    super::{
        columns::{Json, Key, Lenient, PartyName, Word},
        kept::LARGEST,
    },
    rebuild::damaged,
};
use crate::{error::WorkError, infrastructure::early_drafts::EarlyFields};

type Reads = fn(&Row<'_>) -> rusqlite::Result<()>;

/// Every column whose text means something to the program, with its type. A view
/// that nobody can read is no fault: `views` keeps those of newer programs.
const MEANINGS: &[(&str, &str, Reads)] = &[
    ("access_log", "accounts", reads::<Json<Vec<AccountId>>>),
    ("access_log", "day", reads::<Day>),
    ("alert_messages", "message", reads::<Key>),
    ("alerts", "cause", reads::<Word<AlertCause>>),
    ("alerts", "message", reads::<Key>),
    ("alerts", "party", reads::<PartyName>),
    ("alerts", "sort", reads::<Word<AlertSort>>),
    ("alerts", "state", reads::<Word<AlertState>>),
    ("approvals", "content", reads::<Json<ApprovedText>>),
    ("approvals", "party", reads::<PartyName>),
    ("case_messages", "message", reads::<Key>),
    ("case_objects", "kind", reads::<Word<ObjectKind>>),
    ("cases", "answer_way", reads::<Word<AnswerWay>>),
    ("cases", "closed_by", reads::<Word<ClosedBy>>),
    ("cases", "consequence", reads::<Json<Quote>>),
    ("cases", "due", reads::<Json<Deadline>>),
    ("cases", "party", reads::<PartyName>),
    ("cases", "reasons", reads::<Lenient<Reason>>),
    ("cases", "state", reads::<Word<CaseState>>),
    ("decisions", "act", reads::<Word<Act>>),
    ("decisions", "by", reads::<Word<DecidedBy>>),
    ("decisions", "target", reads::<Json<Target>>),
    ("draft_files", "role", reads::<Word<DraftFileRole>>),
    ("drafts", "bcc", reads::<Json<Vec<Address>>>),
    ("drafts", "cc", reads::<Json<Vec<Address>>>),
    ("drafts", "original_kind", reads::<OriginalKind>),
    ("drafts", "reference_ids", reads::<Json<Vec<String>>>),
    ("drafts", "sender", reads::<Json<Address>>),
    ("drafts", "to_whom", reads::<Json<Vec<Address>>>),
    ("early_drafts", "content", reads::<Json<EarlyFields>>),
    ("incidents", "started_by", reads::<Key>),
    ("incidents", "why", reads::<Json<Broken>>),
    ("jobs", "change", reads::<Json<MailChange>>),
    ("jobs", "origin", reads::<Word<JobOrigin>>),
    ("jobs", "state", reads::<Word<JobState>>),
    ("kept", "message", reads::<Key>),
    ("objects", "kind", reads::<Word<ObjectKind>>),
    ("observations", "hop", reads::<Network>),
    ("observations", "message", reads::<Key>),
    ("organisations", "answer_way", reads::<Word<AnswerWay>>),
    ("outbox", "blind_copies", reads::<Json<Vec<Address>>>),
    ("outbox", "filing", reads::<Word<Filing>>),
    ("outbox", "recipients", reads::<Json<Vec<String>>>),
    ("outbox", "result", reads::<Json<SendResult>>),
    ("outbox", "state", reads::<Word<OutgoingState>>),
    ("person_addresses", "email", reads::<Lowercase>),
    ("returns", "item", reads::<Item>),
    ("state_notices", "message", reads::<Key>),
    ("state_notices", "party", reads::<PartyName>),
    ("state_notices", "state", reads::<Word<ServiceState>>),
    ("state_notices", "topic", reads::<Word<Topic>>),
    ("step_items", "labels_before", reads::<Json<Vec<String>>>),
    ("step_items", "message", reads::<Key>),
    ("step_items", "outcome", reads::<Word<ItemOutcome>>),
    ("steps", "action", reads::<Json<StepAction>>),
    ("steps", "state", reads::<Word<StepState>>),
    ("texts", "print", reads::<Json<TextPrint>>),
    ("incident_limits", "party", reads::<PartyName>),
    ("incident_limits", "topic", reads::<Word<Topic>>),
    ("unsubscribed", "marks", reads::<Json<BulkMarks>>),
    ("unsubscribed", "message", reads::<Key>),
    ("unsubscribed", "result", reads::<Json<UnsubscribeResult>>),
    ("unsubscribed", "state", reads::<Word<UnsubscribeState>>),
];

/// Questions that have to be answered with nothing.
const FAULTS: &[(&str, &str)] = &[
    (
        "people who stand under each other in a circle",
        "WITH RECURSIVE found(id) AS (
             SELECT id FROM people WHERE merged_into IS NULL
             UNION SELECT people.id FROM people JOIN found ON merged_into = found.id)
         SELECT 1 FROM people WHERE id NOT IN (SELECT id FROM found)",
    ),
    (
        "half a sentence",
        "SELECT 1 FROM texts WHERE length(sentences) % 8 <> 0",
    ),
    (
        "an original without its parts",
        "SELECT 1 FROM drafts WHERE CASE original_kind WHEN 'attached' THEN original_name IS NULL
             ELSE original_kind IS NOT NULL AND (original_intro IS NULL OR original_text IS NULL)
             END",
    ),
    ("a row without its owner", "PRAGMA foreign_key_check"),
];

pub(super) fn check(own: &Connection) -> Result<(), WorkError> {
    for (table, column, reads) in MEANINGS {
        let mut statement = own.prepare(&format!("SELECT DISTINCT {column} FROM {table}"))?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            reads(row).map_err(|error| damaged(&format!("{column} in {table}: {error}")))?;
        }
    }
    for (fault, question) in FAULTS {
        if own.prepare(question)?.exists([])? {
            return Err(damaged(fault));
        }
    }
    check_sources(own)
}

/// Each kept mail unfolds to exactly the size it names, and to no more than
/// Letter keeps, so none is a small file that fills the memory.
fn check_sources(own: &Connection) -> Result<(), WorkError> {
    let mut statement = own.prepare("SELECT size, source FROM kept")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let size = u64::try_from(row.get::<_, i64>(0)?).unwrap_or_default();
        let source = row.get_ref(1)?.as_blob().map_err(rusqlite::Error::from)?;
        if size > LARGEST {
            return Err(damaged("a kept mail is too large"));
        }
        let mut unfolded = ZlibDecoder::new(source).take(size.saturating_add(1));
        let found = std::io::copy(&mut unfolded, &mut std::io::sink());
        if !found.is_ok_and(|found| found == size) {
            return Err(damaged("a kept mail does not have its size"));
        }
    }
    Ok(())
}

fn reads<T: FromSql>(row: &Row<'_>) -> rusqlite::Result<()> {
    row.get::<_, Option<T>>(0).map(drop)
}

fn is(is_right: bool) -> FromSqlResult<()> {
    is_right.then_some(()).ok_or(FromSqlError::InvalidType)
}

struct Day;

impl FromSql for Day {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let day = value.as_str()?;
        is(day
            .parse::<chrono::NaiveDate>()
            .is_ok_and(|read| read.to_string() == day))?;
        Ok(Self)
    }
}

struct Network;

impl FromSql for Network {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        is(value.as_str()?.parse::<IpAddr>().is_ok())?;
        Ok(Self)
    }
}

struct OriginalKind;

impl FromSql for OriginalKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        is(["quoted", "forwarded", "attached"].contains(&value.as_str()?))?;
        Ok(Self)
    }
}

/// How addresses are looked up.
struct Lowercase;

impl FromSql for Lowercase {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        is(text == text.trim().to_lowercase())?;
        Ok(Self)
    }
}

/// `case:7` or `mail:<key>`.
struct Item;

impl FromSql for Item {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        is(match value.as_str()?.split_once(':') {
            Some(("case", id)) => id.parse::<i64>().is_ok_and(|read| read.to_string() == id),
            Some(("mail", key)) => MessageKey::parse(key).is_some(),
            _ => false,
        })?;
        Ok(Self)
    }
}
