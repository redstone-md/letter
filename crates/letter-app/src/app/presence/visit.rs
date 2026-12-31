//! What a second start says to the running program, through a local socket that
//! only the same data folder leads to.
//!
//! A word has five bytes. Behind that of a letter stands its link, after two
//! bytes with the length. The answer comes when the wish was taken.

use std::{
    ffi::OsStr,
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use interprocess::local_socket::{
    GenericFilePath, ListenerOptions, Name, Stream, ToFsName as _, prelude::*,
};
use sha2::{Digest as _, Sha256};

use super::{Wish, Wishes};

const OPEN: &[u8; 5] = b"open\n";
const WRITE: &[u8; 5] = b"mail\n";
const LEAVE: &[u8; 5] = b"quit\n";
const HEARD: &[u8; 5] = b"done\n";

/// Passes the wish and waits for the answer, which a program that is ending
/// does not give. On a thread, because pipes on Windows know no time limit.
pub(super) fn ask(data: &Path, wish: &Wish, limit: Duration) -> anyhow::Result<()> {
    let name = name(data)?;
    let words = words_of(wish)?;
    let (done, answer) = mpsc::channel();
    thread::spawn(move || {
        let talk = || {
            let mut stream = Stream::connect(name)?;
            stream.write_all(&words)?;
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

fn words_of(wish: &Wish) -> anyhow::Result<Vec<u8>> {
    Ok(match wish {
        Wish::Open(None) => OPEN.to_vec(),
        Wish::Leave => LEAVE.to_vec(),
        Wish::Write(link) => {
            let length = u16::try_from(link.len())?;
            [WRITE, &length.to_be_bytes()[..], link.as_bytes()].concat()
        }
        _ => anyhow::bail!("no wish of another start"),
    })
}

pub(super) fn listen(data: &Path, wishes: Wishes) -> anyhow::Result<()> {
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
    let wish = match &word {
        OPEN => Wish::Open(None),
        LEAVE => Wish::Leave,
        WRITE => {
            let mut length = [0; 2];
            visit.read_exact(&mut length)?;
            let mut link = vec![0; u16::from_be_bytes(length).into()];
            visit.read_exact(&mut link)?;
            Wish::Write(String::from_utf8(link)?)
        }
        _ => anyhow::bail!("unknown word"),
    };
    // Fails while the program is ending; the visitor becomes the first then.
    wishes.unbounded_send(wish)?;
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
