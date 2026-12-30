//! The file itself: a zip archive that is written and read from front to back.
//! Its directory at the end is never asked, so there is one truth about what
//! stands in it.

use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Seek, Write},
    path::{Path, PathBuf},
};

use tempfile::TempDir;
use zip::{
    CompressionMethod, ZipWriter, read::read_zipfile_from_stream, result::ZipError,
    write::SimpleFileOptions,
};

use super::{
    error::TransferError,
    manifest::{Manifest, PartName},
};
use crate::migrations::Migrations;

/// Text and rows shrink to a tenth. A file that grows much more than this was
/// made to fill a disk.
const MOST_GROWTH: u64 = 200;
const ALWAYS_ALLOWED: u64 = 64 * 1024 * 1024;

/// A part on its way into the file.
pub(super) enum Source {
    Text(String),
    File(PathBuf),
}

impl Source {
    pub fn size(&self) -> io::Result<u64> {
        match self {
            Self::Text(text) => Ok(u64::try_from(text.len()).unwrap_or(u64::MAX)),
            Self::File(path) => Ok(path.metadata()?.len()),
        }
    }
}

/// Writes the manifest and the parts it names.
pub(super) fn pack(
    target: &mut File,
    manifest: &Manifest,
    parts: &[(PartName, Source)],
) -> Result<(), TransferError> {
    let mut archive = ZipWriter::new(BufWriter::new(target));
    let text = serde_json::to_vec_pretty(manifest).map_err(io::Error::from)?;
    add(&mut archive, Manifest::ENTRY, false, &mut text.as_slice())?;
    for (name, source) in parts {
        match source {
            Source::Text(text) => add(&mut archive, &name.entry(), false, &mut text.as_bytes())?,
            // It may be larger than the short form of a size allows.
            Source::File(path) => add(&mut archive, &name.entry(), true, &mut File::open(path)?)?,
        }
    }
    archive.finish().map_err(broken)?.flush()?;
    Ok(())
}

fn add(
    archive: &mut ZipWriter<impl Write + Seek>,
    entry: &str,
    is_large: bool,
    source: &mut impl Read,
) -> Result<(), TransferError> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(is_large)
        .unix_permissions(0o600);
    archive.start_file(entry, options).map_err(broken)?;
    io::copy(source, archive)?;
    Ok(())
}

/// The parts of a file, each with exactly the size it was said to have.
pub(super) struct Package {
    pub manifest: Manifest,
    pub texts: Vec<(PartName, String)>,
    /// A database of unknown origin.
    pub work: PathBuf,
    /// Holds `work` and goes with this value.
    pub folder: TempDir,
}

impl Package {
    pub const WORK: &str = "unread.sqlite3";

    pub fn open(file: &Path, folder: TempDir) -> Result<Self, TransferError> {
        let packed = File::open(file)?;
        let largest = packed.metadata()?.len().saturating_mul(MOST_GROWTH);
        let largest = largest.max(ALWAYS_ALLOWED);
        let mut packed = BufReader::new(packed);
        let mut heading = Vec::new();
        unpack(
            &mut packed,
            Manifest::ENTRY,
            Manifest::LARGEST,
            &mut heading,
        )
        .map_err(|error| match error {
            TransferError::Damaged(_) | TransferError::TooLarge => TransferError::NotAnExport,
            other => other,
        })?;
        let manifest = Manifest::parse(&heading, Migrations::default().newest())?;
        let parts = manifest.named_parts()?;
        let sizes = parts.iter().map(|(_, size)| *size);
        if sizes.fold(0, u64::saturating_add) > largest {
            return Err(TransferError::TooLarge);
        }
        let work = folder.path().join(Self::WORK);
        let mut has_work = false;
        let mut texts = Vec::new();
        for (name, size) in parts {
            let found = if name == PartName::Work {
                has_work = true;
                unpack(&mut packed, &name.entry(), size, &mut File::create(&work)?)?
            } else {
                let mut bytes = Vec::new();
                let found = unpack(&mut packed, &name.entry(), size, &mut bytes)?;
                let text = String::from_utf8(bytes)
                    .map_err(|error| TransferError::Damaged(error.to_string()))?;
                texts.push((name, text));
                found
            };
            if found != size {
                return Err(TransferError::Damaged("a part is too short".into()));
            }
        }
        if !has_work
            || read_zipfile_from_stream(&mut packed)
                .map_err(broken)?
                .is_some()
        {
            return Err(TransferError::Damaged("other parts than named".into()));
        }
        Ok(Self {
            manifest,
            texts,
            work,
            folder,
        })
    }
}

/// Unpacks the next entry, which has to have this name, and returns its size.
/// Reading to the end compares the checksum.
fn unpack(
    packed: &mut impl Read,
    entry: &str,
    largest: u64,
    target: &mut impl Write,
) -> Result<u64, TransferError> {
    let found = read_zipfile_from_stream(packed).map_err(broken)?;
    let found = found.filter(|found| found.name().is_ok_and(|name| name == entry));
    let found = found.ok_or_else(|| TransferError::Damaged(format!("{entry} is missing")))?;
    let size = io::copy(&mut Reading(found).take(largest.saturating_add(1)), target);
    let size = size.map_err(|error| match error.get_ref() {
        Some(inner) if inner.is::<Unreadable>() => TransferError::Damaged(error.to_string()),
        _ => TransferError::Files(error),
    })?;
    if size > largest {
        return Err(TransferError::TooLarge);
    }
    Ok(size)
}

/// Tells an error of the file that is read from one of the disk that is
/// written to.
struct Reading<R>(R);

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct Unreadable(io::Error);

impl<R: Read> Read for Reading<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer).map_err(|error| match error.kind() {
            io::ErrorKind::Interrupted => error,
            kind => io::Error::new(kind, Unreadable(error)),
        })
    }
}

fn broken(error: ZipError) -> TransferError {
    match error {
        ZipError::Io(error) if error.kind() != io::ErrorKind::UnexpectedEof => {
            TransferError::Files(error)
        }
        other => TransferError::Damaged(other.to_string()),
    }
}
