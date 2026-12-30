//! Shows the second reader what it is trained and measured on.
//!
//! ```sh
//! LETTER_CORPUS=/path/to/collections LETTER_SENTENCES=/path/to/list.jsonl \
//!     cargo run --release -p letter-attention --example second_opinion
//! ```
//!
//! Writes for every mail the sentences that the reader sees, exactly as the
//! program cuts them, and the weight it gives. `LETTER_READER` names a file
//! with other trained numbers. It also prints how long a mail takes and what
//! the reader costs in memory.

#[path = "../../tests/whole_mail/post.rs"]
#[allow(dead_code, reason = "only a part of it is needed")]
mod post;
#[path = "../../tests/whole_mail/sample.rs"]
#[allow(dead_code, reason = "only a part of it is needed")]
mod sample;

use std::{
    env,
    error::Error,
    fmt::Write as _,
    fs,
    hint::black_box,
    time::{Duration, Instant},
};

use letter_attention::{SecondOpinion, SmallReader, sentences_seen};
use letter_core::MessageContent;
use letter_mail::{MimeParser, ReadStage};
use serde_json::json;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = env::var_os("LETTER_CORPUS").ok_or("LETTER_CORPUS names no folder")?;
    let before = resident();
    let start = Instant::now();
    let reader = match env::var_os("LETTER_READER") {
        Some(path) => SmallReader::from_bytes(fs::read(path)?.leak())?,
        None => SmallReader::new(),
    };
    let loading = start.elapsed();
    let mut files: Vec<_> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|path| path.extension().is_some_and(|kind| kind == "jsonl"));
    files.sort();
    let list_path = env::var_os("LETTER_SENTENCES");
    let mut list = String::new();
    let mut times: Vec<Duration> = Vec::new();
    for file in &files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        for sample in sample::read_all(&fs::read_to_string(file)?)? {
            let raw = post::raw(&sample);
            let mail = MimeParser.parse(raw.as_bytes(), Some(post::arrival()), ReadStage::Complete);
            let content = mail.ok_or("the mail cannot be read")?.content;
            let look = reader.look(&content, &[]);
            times.push(quickest(&reader, &content));
            if list_path.is_none() {
                continue;
            }
            let parts: Vec<Vec<&str>> = sentences_seen(&content)
                .iter()
                .map(|part| {
                    let words = part.iter().filter_map(|source| {
                        let text = content.text_of(source.part)?;
                        text.get(source.start..source.end)
                    });
                    words.collect()
                })
                .collect();
            let line = json!({
                "file": name, "id": sample.id, "parts": parts,
                "weight": look.map(|look| look.weight),
            });
            writeln!(list, "{line}")?;
        }
    }
    if let Some(path) = list_path {
        fs::write(path, list)?;
    }
    times.sort_unstable();
    let at = |percent: usize| {
        times
            .get(times.len() * percent / 100)
            .copied()
            .unwrap_or_default()
    };
    println!(
        "{} mails; made ready in {loading:?}; a mail takes {:?} (middle), {:?} (99 of 100), {:?} (longest)",
        times.len(),
        at(50),
        at(99),
        times.last().copied().unwrap_or_default(),
    );
    if let (Some(before), Some(now)) = (before, resident()) {
        println!(
            "resident memory of the numbers and of one file of mail: {} kB",
            now - before
        );
    }
    Ok(())
}

/// The shortest of a few rounds, for other programs use the machine as well.
fn quickest(reader: &SmallReader, content: &MessageContent) -> Duration {
    let rounds = (0..5).map(|_| {
        let start = Instant::now();
        black_box(reader.look(content, &[]));
        start.elapsed()
    });
    rounds.min().unwrap_or_default()
}

/// Resident memory in kB, where the system tells it.
fn resident() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}
