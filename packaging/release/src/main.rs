//! The command line of `letter-release`.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use chrono::{DateTime, DurationRound, TimeDelta, Utc};
use clap::{Args, Parser, Subcommand};
use letter_release::{Checked, KeyFile, NewRelease, ReleaseError, ReleaseFolder};
use letter_updates::{TrustedKeys, Version};

/// Describes and signs a release of Letter. Uploads nothing.
#[derive(Parser)]
#[command(name = "letter-release", version)]
struct Cli {
    #[command(subcommand)]
    act: Act,
}

#[derive(Subcommand)]
enum Act {
    /// Makes a private key, protected by a password, and prints the public one.
    NewKey {
        /// Where the private key will lie; never in the repository.
        #[arg(long, env = "LETTER_RELEASE_KEY")]
        key: PathBuf,
    },
    /// Describes and signs the files of a version.
    Describe {
        #[command(flatten)]
        signing: Signing,
        #[arg(long)]
        version: Version,
        /// Plain text that Letter shows, by language: en=notes.en.txt
        #[arg(long)]
        notes: Vec<String>,
    },
    /// Signs an unchanged release for another time.
    Renew {
        #[command(flatten)]
        signing: Signing,
    },
    /// Reads a release as Letter will read it.
    Check {
        /// The public key, or several with commas between them.
        #[arg(long, env = "LETTER_UPDATE_KEYS")]
        public_keys: String,
        #[arg(long)]
        folder: PathBuf,
    },
}

#[derive(Args)]
struct Signing {
    /// The private key.
    #[arg(long, env = "LETTER_RELEASE_KEY")]
    key: PathBuf,
    /// Holds the files called letter-<version>-<system>-<architecture>.<ending>.
    #[arg(long)]
    folder: PathBuf,
    /// Letter refuses the description after so many days.
    #[arg(long, default_value_t = 90, value_parser = clap::value_parser!(i64).range(1..=365))]
    days: i64,
}

fn main() -> ExitCode {
    match run(Cli::parse().act) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("letter-release: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(act: Act) -> Result<(), ReleaseError> {
    let now = whole_second(Utc::now());
    let checked = match act {
        Act::NewKey { key } => {
            let public = KeyFile::at(&key)?.create(None)?;
            println!("Private key: {}", key.display());
            println!("Public key, for LETTER_UPDATE_KEYS: {public}");
            return Ok(());
        }
        Act::Describe {
            signing,
            version,
            notes,
        } => {
            let release = NewRelease {
                version,
                notes: notes
                    .iter()
                    .map(|notes| read_notes(notes))
                    .collect::<Result<BTreeMap<_, _>, _>>()?,
                published: now,
                lifetime: TimeDelta::days(signing.days),
            };
            let signer = KeyFile::at(&signing.key)?.unlock(None)?;
            ReleaseFolder::new(signing.folder).describe(release, &signer)?
        }
        Act::Renew { signing } => {
            let signer = KeyFile::at(&signing.key)?.unlock(None)?;
            ReleaseFolder::new(signing.folder).renew(now, TimeDelta::days(signing.days), &signer)?
        }
        Act::Check {
            public_keys,
            folder,
        } => ReleaseFolder::new(folder).check(&TrustedKeys::parse(&public_keys)?, now)?,
    };
    report(&checked);
    Ok(())
}

fn report(checked: &Checked) {
    println!("Letter {} is signed and complete:", checked.version);
    for file in &checked.files {
        println!("  {file}");
    }
}

fn read_notes(text: &str) -> Result<(String, String), ReleaseError> {
    let (language, path) = text
        .split_once('=')
        .filter(|(language, path)| !language.is_empty() && !path.is_empty())
        .ok_or_else(|| ReleaseError::Notes(text.to_owned()))?;
    let notes = fs::read_to_string(path).map_err(|source| ReleaseError::File {
        path: Path::new(path).to_path_buf(),
        source,
    })?;
    Ok((language.to_owned(), notes.trim().to_owned()))
}

fn whole_second(now: DateTime<Utc>) -> DateTime<Utc> {
    now.duration_trunc(TimeDelta::seconds(1)).unwrap_or(now)
}
