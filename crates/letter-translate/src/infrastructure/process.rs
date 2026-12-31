//! The side that starts the helper process, talks to it and stops it.

use std::{
    ffi::OsString,
    ops::Range,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::MissedTickBehavior,
};

use crate::{
    application::ports::{Engine, Sentence},
    domain::error::TranslationError,
};

/// The time between two looks at the process.
const LOOK: Duration = Duration::from_millis(250);
/// For one sentence, on a slow computer with much to do.
const LONGEST: Duration = Duration::from_secs(90);
/// Bytes of memory; two languages need about 150 MB.
const MEMORY: u64 = 512 * 1024 * 1024;

/// What to start: a program that does nothing but
/// `letter_translator::translate_lines`.
#[derive(Debug, Clone)]
pub struct Program {
    pub path: PathBuf,
    pub arguments: Vec<OsString>,
}

#[derive(Serialize)]
struct Load<'a> {
    load: &'a [PathBuf],
}

#[derive(Serialize)]
struct Ask<'a> {
    id: u64,
    text: &'a str,
    ranges: Vec<[usize; 2]>,
}

#[derive(Deserialize)]
struct Answer {
    id: u64,
    text: String,
    ranges: Vec<Option<[usize; 2]>>,
}

/// A helper with its languages. It ends with this value.
pub struct Running {
    child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    system: System,
    last: u64,
}

impl Running {
    /// Each folder holds the files of one model.
    pub async fn start(program: &Program, models: &[PathBuf]) -> Result<Self, TranslationError> {
        let failed = TranslationError::NotStarted;
        let mut command = Command::new(&program.path);
        command
            .args(&program.arguments)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            /// Else a console window flashes up.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
            // The system libraries are found by it.
            command.envs(std::env::vars_os().filter(|(name, _)| name == "SystemRoot"));
        }
        let mut child = command.spawn().map_err(failed)?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(TranslationError::Ended);
        };
        let mut running = Self {
            child,
            input,
            output: BufReader::new(output).lines(),
            system: System::new().map_err(|error| failed(std::io::Error::other(error)))?,
            last: 0,
        };
        running.write(&Load { load: models }).await?;
        Ok(running)
    }

    /// The helper ends by itself when nobody asked it for a while.
    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    async fn write(&mut self, line: &impl Serialize) -> Result<(), TranslationError> {
        let mut line = serde_json::to_vec(line).map_err(|_| TranslationError::Ended)?;
        line.push(b'\n');
        let written = async {
            self.input.write_all(&line).await?;
            self.input.flush().await
        };
        written.await.map_err(|_| TranslationError::Ended)
    }

    /// Waits for the next line and keeps an eye on the process.
    async fn read(&mut self) -> Result<String, TranslationError> {
        let started = Instant::now();
        let id = self.child.id().map(Pid::from_u32);
        let mut looks = tokio::time::interval(LOOK);
        looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                line = self.output.next_line() => {
                    return line.ok().flatten().ok_or(TranslationError::Ended);
                }
                _ = looks.tick() => {
                    let memory = id.map_or(0, |id| memory(&mut self.system, id));
                    if started.elapsed() > LONGEST || memory > MEMORY {
                        return Err(TranslationError::TooHeavy);
                    }
                }
            }
        }
    }
}

fn memory(system: &mut System, id: Pid) -> u64 {
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[id]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    system.process(id).map_or(0, sysinfo::Process::memory)
}

#[async_trait]
impl Engine for Running {
    async fn sentence(
        &mut self,
        text: &str,
        ranges: &[Range<usize>],
    ) -> Result<Sentence, TranslationError> {
        self.last += 1;
        let ranges = ranges
            .iter()
            .map(|range| [range.start, range.end])
            .collect();
        let ask = Ask {
            id: self.last,
            text,
            ranges,
        };
        self.write(&ask).await?;
        let line = self.read().await?;
        let answer: Answer = serde_json::from_str(&line).map_err(|_| TranslationError::Ended)?;
        if answer.id != self.last {
            return Err(TranslationError::Ended);
        }
        let place = |range: Option<[usize; 2]>| {
            let range = range.map(|[start, end]| start..end)?;
            // A place in the middle of a letter would be a panic later.
            answer.text.get(range.clone()).map(|_| range)
        };
        let ranges = answer.ranges.iter().copied().map(place).collect();
        Ok(Sentence {
            text: answer.text,
            ranges,
        })
    }
}

impl Program {
    /// Takes a faster helper instead, when it is there and the processor can
    /// run it.
    pub fn or_faster(self, helper: &Path) -> Self {
        if !has_fast_processor() || !helper.is_file() {
            return self;
        }
        Self {
            path: helper.to_owned(),
            arguments: Vec::new(),
        }
    }
}

/// Whether programs for `x86-64-v3` run here.
#[cfg(target_arch = "x86_64")]
fn has_fast_processor() -> bool {
    is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("bmi2")
        && is_x86_feature_detected!("lzcnt")
        && is_x86_feature_detected!("movbe")
        && is_x86_feature_detected!("f16c")
}

/// Other processors have one kind of helper.
#[cfg(not(target_arch = "x86_64"))]
fn has_fast_processor() -> bool {
    false
}
