//! The command line of `letter-release`.

use std::{path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};
use letter_release::{KeyFile, ReleaseError, ReleaseFolder};
use letter_updates::TrustedKeys;

/// Signs a release of Letter. Uploads nothing.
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
    /// Checks the files of a release against SHA256SUMS and signs that.
    Sign {
        /// The private key.
        #[arg(long, env = "LETTER_RELEASE_KEY")]
        key: PathBuf,
        /// Holds all files of the release.
        #[arg(long)]
        folder: PathBuf,
    },
    /// Reads a signed release as Letter will read it.
    Check {
        /// The public key, or several with commas between them.
        #[arg(long, env = "LETTER_UPDATE_KEYS")]
        public_keys: String,
        #[arg(long)]
        folder: PathBuf,
    },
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
    let files = match act {
        Act::NewKey { key } => {
            let public = KeyFile::at(&key)?.create(None)?;
            println!("Private key: {}", key.display());
            println!("Public key, for LETTER_UPDATE_KEYS: {public}");
            return Ok(());
        }
        Act::Sign { key, folder } => {
            let signer = KeyFile::at(&key)?.unlock(None)?;
            ReleaseFolder::new(folder).sign(&signer)?
        }
        Act::Check {
            public_keys,
            folder,
        } => ReleaseFolder::new(folder).check(&TrustedKeys::parse(&public_keys)?)?,
    };
    println!("Signed and complete:");
    for file in &files {
        println!("  {file}");
    }
    Ok(())
}
