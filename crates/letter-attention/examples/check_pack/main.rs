//! Shows the author of a language every mistake in its files, and how each
//! mail of a collection is read with them.
//!
//! ```sh
//! check_pack WORDS CODE [COLLECTION.jsonl]... [--id ID]... [--all]
//! ```
//!
//! `WORDS` is the folder `crates/letter-attention/words`, `CODE` that of the
//! language. The files are read when the program starts, so nothing has to be
//! built after a change. Without `--all` only mail that was read wrongly
//! appears; `--id` shows a single one.

#[path = "../../tests/memory/history.rs"]
mod history;
#[path = "../../tests/memory/ledger.rs"]
mod ledger;
#[allow(dead_code, reason = "the example `measure_corpus` reads the times")]
#[path = "../../tests/whole_mail/mailbox.rs"]
mod mailbox;
#[path = "../../tests/whole_mail/post.rs"]
mod post;
#[path = "../../tests/whole_mail/sample.rs"]
mod sample;
mod show;
#[path = "../../tests/whole_mail/verdict.rs"]
mod verdict;

use std::{collections::BTreeMap, env, error::Error, fs, path::Path, sync::Arc};

use letter_attention::{Language, Packs, WordRules};

use crate::{mailbox::Judge, sample::Sample};

/// What stands on the command line.
struct Wishes {
    words: String,
    language: Language,
    collections: Vec<String>,
    ids: Vec<String>,
    shows_all: bool,
}

const USAGE: &str = "check_pack WORDS CODE [COLLECTION.jsonl]... [--id ID]... [--all]";

impl Wishes {
    fn read(mut words: impl Iterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let folder = words.next().ok_or(USAGE)?;
        let code = words.next().ok_or(USAGE)?;
        let language =
            Language::from_code(&code).ok_or_else(|| format!("no language has the code {code}"))?;
        let mut wishes = Self {
            words: folder,
            language,
            collections: Vec::new(),
            ids: Vec::new(),
            shows_all: false,
        };
        while let Some(word) = words.next() {
            match word.as_str() {
                "--all" => wishes.shows_all = true,
                "--id" => wishes.ids.push(words.next().ok_or(USAGE)?),
                _ => wishes.collections.push(word),
            }
        }
        Ok(wishes)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let wishes = Wishes::read(env::args().skip(1))?;
    let (packs, unread) = Packs::from_folder(Path::new(&wishes.words));
    let mistakes = unread.into_iter().chain(packs.mistakes(wishes.language));
    let mut count = 0;
    for mistake in mistakes {
        println!("MISTAKE {mistake}");
        count += 1;
    }
    println!("{count} mistakes in {}", wishes.language.code());
    let judge = Judge::new(WordRules::with_packs(Arc::new(packs)));
    let mut wrong: BTreeMap<&str, usize> = BTreeMap::new();
    let mut unheard = 0;
    let mut read = 0;
    for collection in &wishes.collections {
        let text = fs::read_to_string(collection)?;
        let samples = sample::read_all(&text).map_err(|error| format!("{collection}: {error}"))?;
        for sample in samples.iter().filter(|sample| wishes.wants(sample)) {
            let judged = judge.judge(sample);
            let heard = judge.words().hear(&judged.evidence.content);
            let faults = verdict::faults(sample, &judged);
            read += 1;
            if !heard.packs.contains(&wishes.language) {
                unheard += 1;
            }
            for fault in &faults {
                *wrong.entry(fault.name()).or_default() += 1;
            }
            if wishes.shows_all || !faults.is_empty() || !wishes.ids.is_empty() {
                println!("{}", show::mail(sample, &judged, &heard, &faults));
            }
        }
    }
    if read > 0 {
        println!("{read} mails, {unheard} not read with this pack, wrong: {wrong:?}");
    }
    if count > 0 {
        return Err("the pack has mistakes".into());
    }
    Ok(())
}

impl Wishes {
    fn wants(&self, sample: &Sample) -> bool {
        self.ids.is_empty() || self.ids.contains(&sample.id)
    }
}
