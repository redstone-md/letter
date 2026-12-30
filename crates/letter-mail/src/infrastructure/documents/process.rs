//! The side that starts the helper process and stops it.

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use super::Verdict;
use crate::domain::document::{DocumentState, DocumentText};

/// The time between two looks at the process.
const LOOK: Duration = Duration::from_millis(10);

/// What one file may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentLimits {
    /// Bytes of the file.
    pub file: usize,
    /// Bytes of text; the rest is left out.
    pub text: usize,
    pub time: Duration,
    /// Bytes of memory of the process.
    pub memory: u64,
}

impl Default for DocumentLimits {
    fn default() -> Self {
        Self {
            file: 25 * 1024 * 1024,
            text: 256 * 1024,
            time: Duration::from_secs(15),
            memory: 512 * 1024 * 1024,
        }
    }
}

/// Reads documents, each in a process of its own.
#[derive(Debug, Clone)]
pub struct DocumentReader {
    program: PathBuf,
    arguments: Vec<OsString>,
    limits: DocumentLimits,
}

impl DocumentReader {
    /// `program` with these arguments must do nothing but `read_document`: it
    /// is `letter-document-reader`, or the program itself with an argument
    /// that it looks for first.
    pub fn new(program: PathBuf, arguments: Vec<OsString>) -> Self {
        Self::with_limits(program, arguments, DocumentLimits::default())
    }

    pub fn with_limits(program: PathBuf, arguments: Vec<OsString>, limits: DocumentLimits) -> Self {
        Self {
            program,
            arguments,
            limits,
        }
    }

    /// Blocks until the file is read or a limit is reached. An error means
    /// that the process could not be started; the file may be sound.
    pub fn read(&self, file: &[u8]) -> io::Result<DocumentText> {
        if file.len() > self.limits.file {
            return Ok(DocumentText {
                state: DocumentState::TooLarge,
                text: String::new(),
            });
        }
        let mut process = Guarded(self.start()?);
        let (input, output) = (process.0.stdin.take(), process.0.stdout.take());
        let most = self.limits.text;
        thread::scope(|scope| {
            scope.spawn(move || {
                if let Some(mut input) = input {
                    // A process that ends early closes the pipe.
                    let _ = input.write_all(file);
                }
            });
            let text = scope.spawn(move || {
                let mut text = Vec::new();
                if let Some(output) = output {
                    // One byte more shows that something was left out. The
                    // process cannot write on when the pipe is closed.
                    let read = output.take(most as u64 + 1).read_to_end(&mut text);
                    if let Err(error) = read {
                        tracing::debug!(%error, "the text of a document broke off");
                    }
                }
                text
            });
            let end = self.watch(&mut process.0)?;
            drop(process);
            let text = text.join().unwrap_or_default();
            Ok(self.result(end, text))
        })
    }

    fn start(&self) -> io::Result<Child> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.arguments)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            /// Else a console window flashes up for each file.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
            // The system libraries are found by it.
            command.envs(std::env::vars_os().filter(|(name, _)| name == "SystemRoot"));
        }
        command.spawn()
    }

    fn watch(&self, process: &mut Child) -> io::Result<End> {
        let started = Instant::now();
        let id = Pid::from_u32(process.id());
        let mut system = System::new().map_err(io::Error::other)?;
        loop {
            if let Some(status) = process.try_wait()? {
                return Ok(End::Said(status.code()));
            }
            system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[id]),
                true,
                ProcessRefreshKind::nothing().with_memory(),
            );
            let memory = system.process(id).map_or(0, sysinfo::Process::memory);
            if started.elapsed() > self.limits.time || memory > self.limits.memory {
                return Ok(End::Stopped);
            }
            thread::sleep(LOOK);
        }
    }

    fn result(&self, end: End, mut text: Vec<u8>) -> DocumentText {
        let is_cut = text.len() > self.limits.text;
        text.truncate(self.limits.text);
        let text = String::from_utf8_lossy(&text).trim().to_owned();
        let said = |verdict: Verdict| end == End::Said(Some(verdict as i32));
        let state = if end == End::Stopped {
            DocumentState::TooHeavy
        } else if said(Verdict::Protected) {
            DocumentState::Protected
        } else if is_cut || (said(Verdict::Partly) && !text.is_empty()) {
            DocumentState::Partly
        } else if !said(Verdict::Whole) {
            DocumentState::Broken
        } else if !text.contains(char::is_alphanumeric) {
            DocumentState::NoText
        } else {
            DocumentState::Read
        };
        DocumentText { state, text }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// `None` after a crash.
    Said(Option<i32>),
    /// It took too much.
    Stopped,
}

/// A process that does not outlive its reader.
struct Guarded(Child);

impl Drop for Guarded {
    fn drop(&mut self) {
        // It fails when the process has ended already.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
