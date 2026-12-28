//! Texts and JSON in and out of compressed columns.

use std::io::{self, Read, Write};

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use rusqlite::{
    Row,
    types::Type,
    types::{Value, ValueRef},
};
use serde::{Serialize, de::DeserializeOwned};

type Failure = Box<dyn std::error::Error + Send + Sync>;

pub(super) fn pack(text: &str) -> rusqlite::Result<Vec<u8>> {
    let write = || -> io::Result<Vec<u8>> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(text.as_bytes())?;
        encoder.finish()
    };
    write().map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))
}

pub(super) fn pack_json<T: Serialize>(value: &T) -> rusqlite::Result<Vec<u8>> {
    let text = serde_json::to_string(value)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    pack(&text)
}

/// Shorter texts gain nothing worth the work.
const SHORT: usize = 300;

/// A column that is compressed when that is worth it.
pub(super) fn pack_long(text: &str) -> rusqlite::Result<Value> {
    if text.len() < SHORT {
        return Ok(text.to_owned().into());
    }
    Ok(pack(text)?.into())
}

pub(super) fn unpack_long(row: &Row<'_>, column: &str) -> rusqlite::Result<String> {
    match row.get_ref(column)? {
        ValueRef::Blob(_) => Ok(unpack(row, column)?.unwrap_or_default()),
        _ => row.get(column),
    }
}

/// The text of a compressed column; `None` when it is NULL.
pub(super) fn unpack(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<String>> {
    let Some(bytes) = row.get::<_, Option<Vec<u8>>>(column)? else {
        return Ok(None);
    };
    let mut text = String::new();
    match ZlibDecoder::new(bytes.as_slice()).read_to_string(&mut text) {
        Ok(_) => Ok(Some(text)),
        Err(error) => Err(damaged(row, column, error.into())),
    }
}

pub(super) fn unpack_json<T: DeserializeOwned>(row: &Row<'_>, column: &str) -> rusqlite::Result<T> {
    let text = unpack(row, column)?.unwrap_or_default();
    serde_json::from_str(&text).map_err(|error| damaged(row, column, error.into()))
}

pub(super) fn damaged(row: &Row<'_>, column: &str, error: Failure) -> rusqlite::Error {
    let index = row.as_ref().column_index(column).unwrap_or_default();
    rusqlite::Error::FromSqlConversionFailure(index, Type::Blob, error)
}
