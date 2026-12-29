//! Opens a file with the program that the system has for it.

use std::path::Path;

/// No program of this computer takes the file.
#[derive(Debug, thiserror::Error)]
#[error("no program opens this file: {0}")]
pub struct NoProgram(String);

/// Waits until the system has answered, so it belongs on a thread of its own.
#[cfg(target_os = "linux")]
pub fn open(path: &Path) -> Result<(), NoProgram> {
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    /// `xdg-open` may stay until the program is closed again. What it says so
    /// late is about the program and not about the opening.
    const ANSWER: Duration = Duration::from_secs(10);

    let started = Instant::now();
    let mut command = Command::new("xdg-open");
    let status = command.arg(path).stdin(Stdio::null()).status();
    let status = status.map_err(|error| NoProgram(error.to_string()))?;
    if status.success() || started.elapsed() > ANSWER {
        Ok(())
    } else {
        Err(NoProgram(status.to_string()))
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_nothing_opens_is_told() {
        assert!(open(Path::new("/nowhere/at-all.letter-test")).is_err());
    }
}
