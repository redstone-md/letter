//! One running program for each data folder.

use std::{
    ffi::OsStr,
    fs::{self, File, TryLockError},
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use interprocess::local_socket::{
    GenericFilePath, ListenerOptions, Name, Stream, ToFsName as _, prelude::*,
};
use sha2::{Digest as _, Sha256};

use super::{Wish, Wishes};

/// What a start found.
pub enum Claim {
    First(Owner),
    /// The running program opens its window.
    Passed,
    /// Another one holds the folder and does not answer. The user has to be
    /// told, or the start would seem to do nothing.
    Unheard(anyhow::Error),
}

/// Long enough for a program that is just starting or ending.
const PATIENCE: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(50);
const OPEN: &[u8; 5] = b"open\n";
const HEARD: &[u8; 5] = b"done\n";

/// Holds the folder. The system frees it when the process ends, however it
/// ends.
pub struct Owner {
    _lock: File,
}

/// Takes the data folder, or asks its owner to open the window.
pub fn claim(data: &Path, wishes: &Wishes) -> anyhow::Result<Claim> {
    fs::create_dir_all(data)?;
    let data = data.canonicalize()?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join("letter.lock"))?;
    let started = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => {
                // Watching mail matters more than hearing a second start.
                if let Err(error) = listen(&data, wishes.clone()) {
                    tracing::warn!(%error, "a second start will not be heard");
                }
                return Ok(Claim::First(Owner { _lock: lock }));
            }
            Err(TryLockError::Error(error)) => return Err(error.into()),
            Err(TryLockError::WouldBlock) => {}
        }
        let left = PATIENCE.saturating_sub(started.elapsed());
        match ask(&data, left.max(PAUSE)) {
            Ok(()) => return Ok(Claim::Passed),
            // It does not listen yet, or it is just ending.
            Err(_) if started.elapsed() < PATIENCE => thread::sleep(PAUSE),
            Err(error) => return Ok(Claim::Unheard(error)),
        }
    }
}

/// Passes the wish and waits for the answer, which a program that is ending
/// does not give. On a thread, because pipes on Windows know no time limit.
fn ask(data: &Path, limit: Duration) -> anyhow::Result<()> {
    let name = name(data)?;
    let (done, answer) = mpsc::channel();
    thread::spawn(move || {
        let talk = || {
            let mut stream = Stream::connect(name)?;
            stream.write_all(OPEN)?;
            let mut word = [0; HEARD.len()];
            stream.read_exact(&mut word)?;
            anyhow::ensure!(&word == HEARD, "unknown answer");
            Ok(())
        };
        // Nobody waits any more after the limit.
        let _late = done.send(talk());
    });
    answer.recv_timeout(limit)?
}

fn listen(data: &Path, wishes: Wishes) -> anyhow::Result<()> {
    let listener = ListenerOptions::new()
        .name(name(data)?)
        // The lock proves that a socket found here is a leftover.
        .try_overwrite(true)
        .create_sync()?;
    thread::Builder::new()
        .name("instance".into())
        .spawn(move || {
            for visit in listener.incoming() {
                let wishes = wishes.clone();
                // A visitor who says nothing must not keep others waiting.
                let heard = thread::Builder::new().spawn(move || {
                    let heard = visit.map_err(Into::into);
                    if let Err(error) = heard.and_then(|visit| hear(visit, &wishes)) {
                        tracing::debug!(%error, "a visitor was not understood");
                    }
                });
                if let Err(error) = heard {
                    tracing::warn!(%error, "a second start was not heard");
                }
            }
        })?;
    Ok(())
}

fn hear(mut visit: Stream, wishes: &Wishes) -> anyhow::Result<()> {
    let mut word = [0; OPEN.len()];
    visit.read_exact(&mut word)?;
    anyhow::ensure!(&word == OPEN, "unknown word");
    // Fails while the program is ending; the visitor becomes the first then.
    wishes.unbounded_send(Wish::Open(None))?;
    Ok(visit.write_all(HEARD)?)
}

/// Short on purpose: the path of a socket may hold about 100 bytes.
fn name(data: &Path) -> anyhow::Result<Name<'static>> {
    let digest = Sha256::digest(data.as_os_str().as_encoded_bytes());
    let id: String = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let path = if cfg!(windows) {
        PathBuf::from(format!(r"\\.\pipe\letter-{id}"))
    } else {
        std::env::var_os("XDG_RUNTIME_DIR")
            .as_deref()
            .map(OsStr::new)
            .map_or_else(std::env::temp_dir, PathBuf::from)
            .join(format!("letter-{id}.sock"))
    };
    Ok(path.to_fs_name::<GenericFilePath>()?)
}

#[cfg(test)]
mod tests {
    use futures::channel::mpsc::unbounded;

    use super::*;

    #[test]
    fn a_second_start_opens_the_first_one_and_a_later_one_takes_over() {
        let folder = tempfile::tempdir().expect("folder");
        let (wishes, mut wished) = unbounded();
        let Ok(Claim::First(owner)) = claim(folder.path(), &wishes) else {
            panic!("the first start");
        };
        let second = claim(folder.path(), &wishes).expect("an answer");
        assert!(matches!(second, Claim::Passed));
        assert_eq!(wished.try_recv().ok(), Some(Wish::Open(None)));

        // It is ending: it hears nothing any more and lets go a moment later.
        drop(wished);
        let ending = thread::spawn(move || {
            thread::sleep(PAUSE * 4);
            drop(owner);
        });
        let (wishes, _wished) = unbounded();
        let third = claim(folder.path(), &wishes).expect("an answer");
        assert!(matches!(third, Claim::First(_)));
        ending.join().expect("ended");
    }
}
