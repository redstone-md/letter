//! Measures the whole triage on collections of invented mail.
//!
//! ```sh
//! LETTER_CORPUS=/path/to/collections LETTER_FAILURES=/path/to/lists \
//!     cargo run -p letter-attention --example measure_corpus
//! ```
//!
//! `LETTER_CORPUS` is a folder of `.jsonl` files, one mail a line; the fields
//! are those of `Sample`. Without `LETTER_FAILURES` only the shares appear.
//!
//! With `LETTER_STREAM` it plays streams of mail in the order of time instead,
//! see `stream`.
//!
//! The id of a mail decides its half. Half A is there to learn from, and its
//! failures are listed. Of half B only shares are ever shown: a rule that was
//! written with one of its mails in view would measure itself.

#[path = "../../tests/memory/history.rs"]
mod history;
#[path = "../../tests/memory/ledger.rs"]
mod ledger;
#[path = "../../tests/whole_mail/mailbox.rs"]
mod mailbox;
#[path = "../../tests/whole_mail/post.rs"]
mod post;
mod report;
#[path = "../../tests/whole_mail/sample.rs"]
mod sample;
mod stream;
mod tally;
#[path = "../../tests/whole_mail/verdict.rs"]
mod verdict;

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use letter_attention::WordRules;
use sha2::{Digest, Sha256};

use crate::{mailbox::Judge, sample::Sample, tally::Tally};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Half {
    A,
    B,
}

impl Half {
    fn of(sample: &Sample) -> Self {
        let digest = Sha256::digest(sample.id.as_bytes());
        if digest[0].is_multiple_of(2) {
            Self::A
        } else {
            Self::B
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    if let Some(folder) = env::var_os("LETTER_STREAM") {
        return stream::run(Path::new(&folder)).map_err(|fault| fault as Box<dyn Error>);
    }
    let folder = env::var_os("LETTER_CORPUS").ok_or("LETTER_CORPUS names no folder")?;
    let lists = env::var_os("LETTER_FAILURES").map(PathBuf::from);
    let judge = Judge::new(WordRules::new());
    let mut shares: BTreeMap<(Half, String, String), Tally> = BTreeMap::new();
    for file in collections(Path::new(&folder))? {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let samples = sample::read_all(&fs::read_to_string(&file)?)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        // The first mail pays for the patterns that are built on demand.
        if let Some(first) = samples.first() {
            judge.judge(first);
        }
        let mut failures = Vec::new();
        for sample in &samples {
            let half = Half::of(sample);
            let judged = judge.judge(sample);
            let faults = verdict::faults(sample, &judged);
            for (collection, language) in [
                (name.as_ref(), sample.lang.as_str()),
                (name.as_ref(), "all"),
                ("all", sample.lang.as_str()),
                ("all", "all"),
            ] {
                let key = (half, collection.to_owned(), language.to_owned());
                shares.entry(key).or_default().add(sample, &judged, &faults);
            }
            if half == Half::A && !faults.is_empty() {
                failures.push(report::failure(sample, &judged, &faults));
            }
        }
        if let Some(lists) = &lists {
            fs::create_dir_all(lists)?;
            let list = report::list(&name, &failures);
            fs::write(lists.join(format!("{name}.md")), list)?;
        }
    }
    println!("half collection  lang  {}", Tally::HEAD);
    for ((half, collection, language), tally) in &shares {
        println!("{half:<4?} {collection:<11} {language:<5} {tally}");
    }
    Ok(())
}

fn collections(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "jsonl") {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(format!("no .jsonl file in {}", folder.display()).into());
    }
    Ok(files)
}
