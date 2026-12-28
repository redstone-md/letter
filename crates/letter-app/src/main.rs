#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod app;
mod attention;
mod mail;
mod messenger;
mod session;
mod settings;
mod shared;
mod workspace;

use clap::{Parser, Subcommand};
use letter_language::Language;
use tracing_subscriber::EnvFilter;

/// The one of glibc keeps what the first reading of a mailbox needed for as
/// long as the program runs, and it runs all day.
#[cfg(target_os = "linux")]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

// The texts are in letter-language. A new file in `locales` counts, too, until
// it is moved there.
rust_i18n::i18n!("locales", fallback = "en", backend = letter_language::Texts);

/// A light desktop mail client.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Arguments {
    /// Show sample mail. Nothing is read from or written to disk.
    #[arg(long)]
    demo: bool,
    /// The language of the demo, also one that is not finished.
    #[arg(long, requires = "demo", value_parser = app::dry_run::spoken)]
    language: Option<Language>,
    /// Start without a window, beside the clock only.
    #[arg(long, conflicts_with = "demo")]
    background: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Serve local mail, read-only, to an AI client over MCP.
    Mcp,
    /// Try the rules on your real mail and write a report. It only reads:
    /// nothing is marked, moved or sent, and Letter's own data stays as it is.
    DryRun(app::dry_run::Options),
}

fn main() -> anyhow::Result<()> {
    // Standard output belongs to the MCP protocol, so logs go to stderr.
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_env("LETTER_LOG").unwrap_or_else(|_| "warn".into()))
        .with_writer(std::io::stderr)
        .init();
    let arguments = Arguments::parse();
    match arguments.command {
        Some(Command::Mcp) => app::mcp::serve(),
        Some(Command::DryRun(options)) => app::dry_run::run(&options),
        None if arguments.demo => app::launch::run_demo(arguments.language),
        None => app::launch::run(arguments.background),
    }
}
