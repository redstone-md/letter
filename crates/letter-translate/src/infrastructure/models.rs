use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use async_trait::async_trait;
use reqwest::{Client, redirect::Policy};
use ruzstd::decoding::StreamingDecoder;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use crate::{
    application::ports::{ModelStore, Progress},
    domain::{
        catalogue::{Model, ModelFile},
        error::ModelError,
    },
};

const CONNECT: Duration = Duration::from_secs(10);
/// A slow line that still moves is not cut.
const SILENCE: Duration = Duration::from_secs(60);
/// The name of a folder that is not complete begins with it.
const PARTIAL: &str = ".partial-";
pub const MODEL: &str = "model";
pub const VOCAB: &str = "vocab";

/// The languages below one folder: `<from>-<to>/<version>/`. A version has its
/// name only when both files are complete and are what the catalogue says.
pub struct Models {
    folder: PathBuf,
    origin: String,
    client: Client,
    /// One download at a time, so that leftovers are nobody's work.
    turn: tokio::sync::Mutex<()>,
}

impl Models {
    /// `origin` is the address before the paths of the catalogue. A request
    /// tells the server the two languages, and nothing about a mail.
    pub fn new(folder: PathBuf, origin: String) -> Result<Self, ModelError> {
        let redirects = Policy::custom(|attempt| {
            if attempt.url().scheme() == "https" && attempt.previous().len() <= 5 {
                attempt.follow()
            } else {
                attempt.error("redirected without encryption or too often")
            }
        });
        let client = Client::builder()
            .user_agent("Letter")
            .referer(false)
            .redirect(redirects)
            .connect_timeout(CONNECT)
            .read_timeout(SILENCE)
            .build()
            .map_err(|error| ModelError::Broken(reason(&error)))?;
        Ok(Self {
            folder,
            origin,
            client,
            turn: tokio::sync::Mutex::default(),
        })
    }

    /// The folder of a model, whether it is there or not.
    pub fn path(&self, model: &Model) -> PathBuf {
        self.direction(model).join(&model.version)
    }

    fn direction(&self, model: &Model) -> PathBuf {
        self.folder.join(model.pair().to_string())
    }

    /// Downloads one file and unpacks it.
    async fn bring(
        &self,
        file: &ModelFile,
        target: PathBuf,
        on_bytes: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<(), ModelError> {
        let changed = || ModelError::Changed {
            name: file.path.clone(),
        };
        let request = self.client.get(format!("{}{}", self.origin, file.path));
        let mut response = request.send().await.map_err(|error| {
            let reason = reason(&error);
            if error.is_connect() || error.is_timeout() {
                ModelError::Unreachable(reason)
            } else {
                ModelError::Broken(reason)
            }
        })?;
        if !response.status().is_success() {
            return Err(ModelError::Status(response.status().as_u16()));
        }
        // The sizes are in our own catalogue, below 50 MB.
        let mut packed = Vec::with_capacity(file.packed as usize);
        while let Some(bytes) = response
            .chunk()
            .await
            .map_err(|error| ModelError::Broken(reason(&error)))?
        {
            if (packed.len() + bytes.len()) as u64 > file.packed {
                return Err(changed());
            }
            packed.extend_from_slice(&bytes);
            on_bytes(packed.len() as u64);
        }
        if sum(&packed) != file.packed_sha256 {
            return Err(changed());
        }
        let file = file.clone();
        tokio::task::spawn_blocking(move || unpack(&packed, &file, &target))
            .await
            .map_err(|_| changed())?
    }
}

#[async_trait]
impl ModelStore for Models {
    fn has(&self, model: &Model) -> bool {
        let folder = self.path(model);
        let is_whole = |name: &str, file: &ModelFile| {
            fs::metadata(folder.join(name)).is_ok_and(|found| found.len() == file.size)
        };
        is_whole(MODEL, &model.model) && is_whole(VOCAB, &model.vocab)
    }

    async fn fetch(&self, model: &Model, progress: Progress) -> Result<(), ModelError> {
        let _turn = self.turn.lock().await;
        if self.has(model) {
            progress(model.download());
            return Ok(());
        }
        fs::create_dir_all(&self.folder).map_err(ModelError::disk(&self.folder))?;
        clear_partial(&self.folder);
        let partial: TempDir = tempfile::Builder::new()
            .prefix(PARTIAL)
            .tempdir_in(&self.folder)
            .map_err(ModelError::disk(&self.folder))?;
        let vocab = partial.path().join(VOCAB);
        self.bring(&model.vocab, vocab, progress.as_ref()).await?;
        let before = model.vocab.packed;
        let on_bytes = |bytes| progress(before + bytes);
        let weights = partial.path().join(MODEL);
        self.bring(&model.model, weights, &on_bytes).await?;

        let path = self.path(model);
        let direction = self.direction(model);
        // An older version, or what is left of this one, goes.
        clear(&direction)?;
        fs::create_dir_all(&direction).map_err(ModelError::disk(&direction))?;
        fs::rename(partial.path(), &path).map_err(ModelError::disk(&path))
    }

    fn remove(&self, model: &Model) -> Result<(), ModelError> {
        clear(&self.direction(model))
    }
}

fn clear(folder: &Path) -> Result<(), ModelError> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(ModelError::disk(folder)(error))
        }
        _ => Ok(()),
    }
}

/// After a crash in the middle of a download.
fn clear_partial(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let is_partial = entry.file_name().to_string_lossy().starts_with(PARTIAL);
        if is_partial && let Err(error) = fs::remove_dir_all(entry.path()) {
            tracing::debug!(%error, "a broken download stays on the disk");
        }
    }
}

/// Writes at most the size that the catalogue names.
fn unpack(packed: &[u8], file: &ModelFile, target: &Path) -> Result<(), ModelError> {
    let changed = || ModelError::Changed {
        name: file.path.clone(),
    };
    let reader = StreamingDecoder::new(packed).map_err(|_| changed())?;
    let mut reader = reader.take(file.size + 1);
    let mut output = File::create(target).map_err(ModelError::disk(target))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut size = 0;
    loop {
        let read = reader.read(&mut buffer).map_err(|_| changed())?;
        if read == 0 {
            break;
        }
        size += read as u64;
        hasher.update(&buffer[..read]);
        let written = output.write_all(&buffer[..read]);
        written.map_err(ModelError::disk(target))?;
    }
    if size != file.size || hex(&hasher.finalize()) != file.sha256 {
        return Err(changed());
    }
    output.sync_all().map_err(ModelError::disk(target))
}

fn sum(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The cause is in the last of the errors, not in the first.
fn reason(error: &dyn std::error::Error) -> String {
    let mut last = error;
    while let Some(cause) = last.source() {
        last = cause;
    }
    last.to_string()
}
