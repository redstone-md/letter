//! How values stand in columns.

use chrono::{DateTime, Utc};
use letter_attention::{MessageKey, OrganisationId, Party};
use rusqlite::{
    Row, ToSql,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ValueRef},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

/// A moment, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Time(pub DateTime<Utc>);

impl ToSql for Time {
    fn to_sql(&self, column: Assign<'_>) -> rusqlite::Result<()> {
        column.assign_int(self.0.timestamp_millis())
    }
}

impl FromSql for Time {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let millis = value.as_i64()?;
        DateTime::from_timestamp_millis(millis)
            .map(Self)
            .ok_or(FromSqlError::OutOfRange(millis))
    }
}

/// A variant without content, stored as its name.
#[derive(Debug, Clone, Copy)]
pub(super) struct Word<T>(pub T);

impl<T: Serialize> ToSql for Word<T> {
    fn to_sql(&self, column: Assign<'_>) -> rusqlite::Result<()> {
        match serde_json::to_value(&self.0) {
            Ok(Value::String(word)) => word.to_sql(column),
            Ok(_) => Err(unstorable("this value has no name")),
            Err(error) => Err(unstorable(error)),
        }
    }
}

impl<T: DeserializeOwned> FromSql for Word<T> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_value(Value::String(value.as_str()?.to_owned()))
            .map(Self)
            .map_err(FromSqlError::other)
    }
}

/// A structured value.
#[derive(Debug, Clone)]
pub(super) struct Json<T>(pub T);

impl<T: Serialize> ToSql for Json<T> {
    fn to_sql(&self, column: Assign<'_>) -> rusqlite::Result<()> {
        serde_json::to_string(&self.0)
            .map_err(unstorable)?
            .to_sql(column)
    }
}

impl<T: DeserializeOwned> FromSql for Json<T> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_str(value.as_str()?)
            .map(Self)
            .map_err(FromSqlError::other)
    }
}

/// A list that leaves out entries a newer program wrote: a case with one
/// reason less is better than no case.
pub(super) struct Lenient<T>(pub Vec<T>);

impl<T: DeserializeOwned> FromSql for Lenient<T> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let Json(entries) = Json::<Vec<Value>>::column_result(value)?;
        let known = entries
            .into_iter()
            .filter_map(|entry| serde_json::from_value(entry).ok());
        Ok(Self(known.collect()))
    }
}

/// The stable name of a message.
pub(super) struct Key(pub MessageKey);

impl FromSql for Key {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        MessageKey::parse(text)
            .map(Self)
            .ok_or(FromSqlError::InvalidType)
    }
}

/// A party as one word: `o:host.example` or `p:user@example.net`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PartyName(pub Party);

impl PartyName {
    pub fn text(party: &Party) -> String {
        match party {
            Party::Organisation(id) => Self::organisation(id.as_str()),
            Party::Person(address) => Self::address(address),
        }
    }

    pub fn organisation(domain: &str) -> String {
        format!("o:{domain}")
    }

    pub fn address(address: &str) -> String {
        format!("p:{}", address.trim().to_lowercase())
    }
}

impl FromSql for PartyName {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()?.split_once(':') {
            Some(("o", domain)) => Ok(Self(Party::Organisation(OrganisationId::new(domain)))),
            Some(("p", address)) => Ok(Self(Party::Person(address.to_owned()))),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

/// Reads the columns of a row by name.
pub(super) trait Columns {
    fn time(&self, name: &str) -> rusqlite::Result<DateTime<Utc>>;
    fn optional_time(&self, name: &str) -> rusqlite::Result<Option<DateTime<Utc>>>;
    fn word<T: DeserializeOwned>(&self, name: &str) -> rusqlite::Result<T>;
    fn key(&self, name: &str) -> rusqlite::Result<MessageKey>;
    fn party(&self, name: &str) -> rusqlite::Result<Party>;
    fn count(&self, name: &str) -> rusqlite::Result<u32>;
}

impl Columns for Row<'_> {
    fn time(&self, name: &str) -> rusqlite::Result<DateTime<Utc>> {
        self.get(name).map(|Time(time)| time)
    }

    fn optional_time(&self, name: &str) -> rusqlite::Result<Option<DateTime<Utc>>> {
        self.get::<_, Option<Time>>(name)
            .map(|time| time.map(|Time(time)| time))
    }

    fn word<T: DeserializeOwned>(&self, name: &str) -> rusqlite::Result<T> {
        self.get(name).map(|Word(value)| value)
    }

    fn key(&self, name: &str) -> rusqlite::Result<MessageKey> {
        self.get(name).map(|Key(key)| key)
    }

    fn party(&self, name: &str) -> rusqlite::Result<Party> {
        self.get(name).map(|PartyName(party)| party)
    }

    fn count(&self, name: &str) -> rusqlite::Result<u32> {
        let count: i64 = self.get(name)?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }
}

fn unstorable(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(error.into())
}
