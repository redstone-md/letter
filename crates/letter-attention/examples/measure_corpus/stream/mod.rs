//! Plays whole months of mail in the order of time.
//!
//! ```sh
//! LETTER_STREAM=/path/to/streams LETTER_CAUSES=/path/to/causes.md \
//!     cargo run -p letter-attention --example measure_corpus
//! ```
//!
//! Every `.jsonl` file is one user with several mailboxes. History, cases,
//! organisations and alerts are kept by the real store. Each stream is played
//! twice: nobody decides anything, and a user decides five rows a day.
//! `LETTER_HISTORY_DAYS` lets so many days pass as history before the first
//! day, as if the mailboxes were added then; without it they begin empty.
//! With `LETTER_REFUSE_CASES` any of the five may be "not a case" for a false
//! case of the day, which counts before the rows.
//! `LETTER_READER` gives the rules the second reader, with the numbers of that
//! file or with `own`, those of the program.
//! `LETTER_ENTRIES` names a file for one line of facts about each mail.

use std::{env, error::Error, fs, path::Path, sync::Arc, thread};

use chrono_tz::Tz;
use letter_attention::WordRules;

mod bell;
mod board;
mod causes;
mod counting;
mod desk;
mod entries;
mod letter;
mod lists;
mod play;
mod post;
mod ranking;
mod report;
mod tables;
mod user;
mod voice;

use play::{Course, Rules};

pub type Fault = Box<dyn Error + Send + Sync>;

/// Where the users of the streams live.
pub const ZONE: Tz = Tz::Europe__Prague;
const DECISIONS: usize = 5;

/// One stream with both ways to play it.
pub struct Played {
    pub name: String,
    /// Nobody decides.
    pub alone: Course,
    pub decided: Course,
}

pub fn run(folder: &Path) -> Result<(), Fault> {
    let history_days = match env::var("LETTER_HISTORY_DAYS") {
        Ok(days) => days.parse()?,
        Err(_) => 0,
    };
    let words = Arc::new(WordRules::new());
    let files = crate::collections(folder).map_err(|error| error.to_string())?;
    let played = thread::scope(|scope| {
        let threads: Vec<_> = files
            .iter()
            .map(|file| {
                let words = words.clone();
                scope.spawn(move || play_file(file, &words, history_days))
            })
            .collect();
        let results = threads.into_iter().map(|thread| {
            let result = thread.join();
            result.unwrap_or_else(|_| Err("a stream ended with a panic".into()))
        });
        results.collect::<Result<Vec<_>, Fault>>()
    })?;
    println!("{}", report::figures(&played));
    if let Some(path) = env::var_os("LETTER_CAUSES") {
        fs::write(path, report::causes(&played, history_days))?;
    }
    if let Some(path) = env::var_os("LETTER_ENTRIES") {
        fs::write(path, entries::table(&played))?;
    }
    Ok(())
}

fn play_file(file: &Path, words: &Arc<WordRules>, history_days: u64) -> Result<Played, Fault> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let lines = fs::read_to_string(file)?;
    let play = |decisions| {
        let letters = letter::read_all(&lines)?;
        let rules = Rules {
            history_days,
            decisions,
            refuses_cases: env::var_os("LETTER_REFUSE_CASES").is_some(),
        };
        play::play(letters, words.clone(), rules)
    };
    let named = |fault: Fault| -> Fault { format!("{}: {fault}", file.display()).into() };
    Ok(Played {
        name: name.into_owned(),
        alone: play(0).map_err(named)?,
        decided: play(DECISIONS).map_err(named)?,
    })
}
