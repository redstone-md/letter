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

use std::{env, error::Error, path::PathBuf};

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
            fill::fill(&store, messages, with_text)?;
        }
        "search" => searches::measure(&store, &AccountId::from_address("account11@example.org"))?,
        "measure" => measure::measure(&store)?,
        other => return Err(format!("unknown command {other}").into()),
    }
    Ok(())
}
