//! One running program for each data folder.

use std::{
    fs::{self, File, TryLockError},
    io::ErrorKind,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use super::{
    Wish, Wishes,
    visit::{ask, listen},
};

/// What a start found.
pub enum Claim {
    First(Owner),
    /// The running program does what was wished.
    Passed,
    /// Another one holds the folder and does not answer. The user has to be
    /// told, or the start would seem to do nothing.
    Unheard(anyhow::Error),
}

/// What became of the wish that the running program ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parting {
    /// There was none.
    Absent,
    Ended,
    /// It has a question about letters that would be lost, or still sends one.
    Stays,
}

/// Long enough for a program that is just starting or ending.
const PATIENCE: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(50);

/// Holds the folder. The system frees it when the process ends, however it
/// ends.
pub struct Owner {
    _lock: File,
}

/// Takes the data folder, or passes the wish of this start to its owner.
pub fn claim(data: &Path, wish: &Wish, wishes: &Wishes) -> anyhow::Result<Claim> {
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
        match ask(&data, wish, left.max(PAUSE)) {
            Ok(()) => return Ok(Claim::Passed),
            // It does not listen yet, or it is just ending.
            Err(_) if started.elapsed() < PATIENCE => thread::sleep(PAUSE),
            Err(error) => return Ok(Claim::Unheard(error)),
        }
    }
}

/// Asks the owner of the folder to end, and waits until it has. An error means
/// that it does not understand, as those before 0.0.2, or does not answer.
pub fn end_owner(data: &Path, limit: Duration) -> anyhow::Result<Parting> {
    // Looking must not leave a folder behind.
    let lock = match File::options().write(true).open(data.join("letter.lock")) {
        Ok(lock) => lock,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Parting::Absent),
        Err(error) => return Err(error.into()),
    };
    let data = data.canonicalize()?;
    let started = Instant::now();
    let mut is_heard = false;
    loop {
        match lock.try_lock() {
            Ok(()) if is_heard => return Ok(Parting::Ended),
            Ok(()) => return Ok(Parting::Absent),
            Err(TryLockError::Error(error)) => return Err(error.into()),
            Err(TryLockError::WouldBlock) => {}
        }
        if is_heard && started.elapsed() >= limit {
            return Ok(Parting::Stays);
        }
        if !is_heard {
            match ask(&data, &Wish::Leave, PATIENCE) {
                Ok(()) => is_heard = true,
                Err(error) if started.elapsed() >= PATIENCE => return Err(error),
                Err(_) => {}
            }
        }
        thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use futures::channel::mpsc::unbounded;

    use super::*;

    #[test]
    fn a_second_start_opens_the_first_one_and_a_later_one_takes_over() {
        let folder = tempfile::tempdir().expect("folder");
        let (wishes, mut wished) = unbounded();
        let open = Wish::Open(None);
        let Ok(Claim::First(owner)) = claim(folder.path(), &open, &wishes) else {
            panic!("the first start");
        };
        let letter = Wish::Write("mailto:eva@example.com?subject=Да".into());
        for wish in [&open, &letter] {
            let second = claim(folder.path(), wish, &wishes).expect("an answer");
            assert!(matches!(second, Claim::Passed));
            assert_eq!(wished.try_recv().ok().as_ref(), Some(wish));
        }

        // It is ending: it hears nothing any more and lets go a moment later.
        drop(wished);
        let ending = thread::spawn(move || {
            thread::sleep(PAUSE * 4);
            drop(owner);
        });
        let (wishes, _wished) = unbounded();
        let third = claim(folder.path(), &open, &wishes).expect("an answer");
        assert!(matches!(third, Claim::First(_)));
        ending.join().expect("ended");
    }

    #[test]
    fn a_setup_program_hears_whether_letter_has_ended() {
        let folder = tempfile::tempdir().expect("folder");
        let end = || end_owner(folder.path(), PAUSE * 2).expect("an answer");
        assert_eq!(end(), Parting::Absent);
        assert_eq!(folder.path().read_dir().expect("folder").count(), 0);

        let (wishes, mut wished) = unbounded();
        let Ok(Claim::First(owner)) = claim(folder.path(), &Wish::Open(None), &wishes) else {
            panic!("the first start");
        };
        assert_eq!(end(), Parting::Stays, "it asks its user");
        assert_eq!(wished.try_recv().ok(), Some(Wish::Leave));

        let ending = thread::spawn(move || {
            while wished.try_recv().is_err() {
                thread::sleep(PAUSE);
            }
            drop(owner);
        });
        let ended = end_owner(folder.path(), PATIENCE).expect("an answer");
        assert_eq!(ended, Parting::Ended);
        ending.join().expect("ended");
        assert_eq!(end(), Parting::Absent);
    }
}
