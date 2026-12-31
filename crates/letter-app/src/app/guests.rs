//! The `letter mcp` that other programs started. Each holds the program files
//! as long as its client lives, so a setup program has to be able to end them.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::bail;

/// Shared by all that serve.
const LOCK: &str = "programs.lock";
/// Other words in it than at the start ask to leave. Nothing has to take them
/// back, so an interrupted setup keeps nobody out.
const CALL: &str = "programs.leave";
const PAUSE: Duration = Duration::from_millis(250);

/// A place among those that serve.
pub struct Guest {
    _lock: File,
    call: PathBuf,
    known: Option<Vec<u8>>,
}

impl Guest {
    pub fn enter(data: &Path) -> io::Result<Self> {
        fs::create_dir_all(data)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(data.join(LOCK))?;
        lock.lock_shared()?;
        let call = data.join(CALL);
        let known = fs::read(&call).ok();
        Ok(Self {
            _lock: lock,
            call,
            known,
        })
    }

    /// Ends when somebody asks to leave.
    pub async fn called(&self) {
        loop {
            tokio::time::sleep(PAUSE).await;
            let now = fs::read(&self.call).ok();
            // Empty is a word that is just being written.
            if now != self.known && now.is_some_and(|word| !word.is_empty()) {
                return;
            }
        }
    }
}

/// Asks all to leave, and waits until they have.
pub fn see_off(data: &Path, limit: Duration) -> anyhow::Result<()> {
    let lock = match File::options().write(true).open(data.join(LOCK)) {
        Ok(lock) => lock,
        // Nobody ever served, and looking must not leave a file behind.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let started = Instant::now();
    let mut is_called = false;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::Error(error)) => return Err(error.into()),
            Err(TryLockError::WouldBlock) => {}
        }
        if started.elapsed() >= limit {
            bail!("a program still reads mail through `letter mcp`");
        }
        if !is_called {
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
            fs::write(data.join(CALL), now.as_nanos().to_string())?;
            is_called = true;
        }
        thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_serve_leave_when_a_setup_program_asks() {
        let folder = tempfile::tempdir().expect("a folder");
        let see_off = || see_off(folder.path(), PAUSE * 20);
        see_off().expect("nobody is there");
        assert_eq!(folder.path().read_dir().expect("a folder").count(), 0);

        // The second round meets the call of the first one.
        for _ in 0..2 {
            let guests = [(); 2].map(|()| Guest::enter(folder.path()).expect("a place"));
            let serving = guests.map(|guest| {
                thread::spawn(move || {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .expect("a runtime");
                    runtime.block_on(guest.called());
                })
            });
            thread::sleep(PAUSE * 2);
            assert!(serving.iter().all(|it| !it.is_finished()));
            see_off().expect("all left");
            for it in serving {
                it.join().expect("left");
            }
        }
    }
}
