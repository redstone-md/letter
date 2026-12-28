//! Measures the mail store with many invented messages.
//!
//! ```text
//! cargo run --release -p letter-mail --example store_scale -- fill <file> [messages] [headers]
//! cargo run --release -p letter-mail --example store_scale -- measure <file>
//! cargo run --release -p letter-mail --example store_scale -- search <file>
//! ```
//!
//! `measure` changes flags and puts them back. Drop the page cache of the
//! system before it to see how a start after a reboot feels.

mod fill;
mod measure;
mod searches;
mod words;

use std::{env, error::Error, fs, path::PathBuf};

use letter_accounts::AccountId;
use letter_mail::MailStore;

const DEFAULT_MESSAGES: usize = 500_000;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (Some(command), Some(path)) = (arguments.first(), arguments.get(1).map(PathBuf::from))
    else {
        return Err("usage: store_scale fill|measure|search <file> [messages]".into());
    };
    let store = MailStore::open(&path)?;
    match command.as_str() {
        "fill" => {
            let messages = match arguments.get(2) {
                Some(number) => number.parse()?,
                None => DEFAULT_MESSAGES,
            };
            let with_text = arguments.get(3).is_none_or(|word| word != "headers");
            let before = bytes_written();
            fill::fill(&store, messages, with_text)?;
            let per_mail = |bytes: u64| bytes as f64 / 1024.0 / messages as f64;
            println!(
                "{:.1} KB of the file for each",
                per_mail(fs::metadata(&path)?.len())
            );
            if let (Some(before), Some(after)) = (before, bytes_written()) {
                println!("{:.1} KB written for each", per_mail(after - before));
            }
        }
        "search" => searches::measure(&store, &AccountId::from_address("account11@example.org"))?,
        "measure" => measure::measure(&store)?,
        other => return Err(format!("unknown command {other}").into()),
    }
    Ok(())
}

/// What this program has sent to the disk, where the system counts it.
fn bytes_written() -> Option<u64> {
    let counters = fs::read_to_string("/proc/self/io").ok()?;
    let line = counters
        .lines()
        .find_map(|line| line.strip_prefix("write_bytes: "))?;
    line.parse().ok()
}
