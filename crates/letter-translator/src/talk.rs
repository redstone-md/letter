use std::{
    fs,
    io::{self, BufRead, Write},
    ops::Range,
    panic::{AssertUnwindSafe, catch_unwind, set_hook},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use fxtranslate::engine::Engine;
use serde::{Deserialize, Serialize};

use crate::leg::translate;

/// The process ends when nobody asked for so long.
const IDLE: Duration = Duration::from_secs(60);

/// The first line: folders with `model` and `vocab`, one after the other.
#[derive(Deserialize)]
struct Load {
    load: Vec<PathBuf>,
}

/// Places are bytes of `text`.
#[derive(Deserialize)]
struct Ask {
    id: u64,
    text: String,
    ranges: Vec<[usize; 2]>,
}

#[derive(Serialize)]
struct Answer {
    id: u64,
    text: String,
    ranges: Vec<Option<[usize; 2]>>,
}

/// The whole work of the helper process: JSON lines from the standard input to
/// the standard output, until the input closes or stays silent for a minute. A
/// program calls this first when it was started as its own helper.
pub fn translate_lines() -> ExitCode {
    // A message could hold words of a mail.
    set_hook(Box::new(|_| {}));
    let (lines, orders) = mpsc::channel();
    // The process ends without waiting for this thread.
    thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let work = AssertUnwindSafe(|| {
        let first = orders.recv().ok()?;
        let engines = load(&first)?;
        loop {
            match orders.recv_timeout(IDLE) {
                Ok(line) => answer(&engines, &line)?,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return Some(()),
            }
        }
    });
    match catch_unwind(work) {
        Ok(Some(())) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

fn load(line: &str) -> Option<Vec<Engine>> {
    let folders: Load = serde_json::from_str(line).ok()?;
    let engine = |folder: &PathBuf| engine(folder);
    folders.load.iter().map(engine).collect()
}

fn engine(folder: &Path) -> Option<Engine> {
    let model = fs::read(folder.join("model")).ok()?;
    let vocab = fs::read(folder.join("vocab")).ok()?;
    Engine::from_bytes(&model, &vocab, &vocab).ok()
}

fn answer(engines: &[Engine], line: &str) -> Option<()> {
    let ask: Ask = serde_json::from_str(line).ok()?;
    let mut text = ask.text;
    let mut ranges: Vec<Option<Range<usize>>> = ask
        .ranges
        .into_iter()
        .map(|[start, end]| Some(start..end))
        .collect();
    for engine in engines {
        text = translate(engine, &text, &mut ranges);
    }
    let ranges = ranges.into_iter();
    let answer = Answer {
        id: ask.id,
        text,
        ranges: ranges
            .map(|range| range.map(|range| [range.start, range.end]))
            .collect(),
    };
    let mut line = serde_json::to_vec(&answer).ok()?;
    line.push(b'\n');
    let mut output = io::stdout().lock();
    output.write_all(&line).and_then(|()| output.flush()).ok()
}
