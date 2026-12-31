//! What is typed behind the name of the program, and which of the two
//! programs answers.

use std::{
    env,
    io::{IsTerminal, stdin},
    path::PathBuf,
    process::{self, ExitCode},
};

use clap::{Parser, Subcommand};
use letter_language::Language;
use letter_mail::Draft;
use rust_i18n::t;

use crate::{app, logging, translation};

/// Set for a console that opened only for this command and closes with it.
const OWN_CONSOLE: &str = "LETTER_OWN_CONSOLE";
/// A Windows program with windows can neither write to the terminal that
/// started it nor hear Ctrl+C there. Debug builds are console programs.
const IS_MUTE: bool = cfg!(all(windows, not(debug_assertions)));

/// A light desktop mail client.
#[derive(Debug, Parser)]
#[command(
    name = "letter",
    version,
    about,
    args_conflicts_with_subcommands = true
)]
struct Arguments {
    /// Show sample mail. No mail is read from or written to disk.
    #[arg(long)]
    demo: bool,
    /// The language of the demo, also one that is not finished.
    #[arg(long, requires = "demo", value_parser = app::dry_run::spoken)]
    language: Option<Language>,
    /// Begin with the tour.
    #[arg(long, requires = "demo")]
    tour: bool,
    /// The look of the demo, by its name in the settings file.
    #[arg(long, requires = "demo")]
    theme: Option<String>,
    /// Start without a window, beside the clock only.
    #[arg(long, conflicts_with = "demo")]
    background: bool,
    /// Open a new letter as a mailto: link asks for it.
    #[arg(value_name = "MAILTO", value_parser = mail_link)]
    link: Option<String>,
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
    /// Ask the running Letter to end, once its letters are out, and wait for it.
    Quit,
    /// Delete the passwords of Letter from the keychain of this computer.
    ForgetPasswords,
}

/// A mistyped command must not look like a link.
fn mail_link(typed: &str) -> Result<String, &'static str> {
    let is_link = Draft::from_link(typed).is_some();
    is_link
        .then(|| typed.to_owned())
        .ok_or("not a command and not a mailto: link")
}

impl Command {
    fn run(&self) -> anyhow::Result<()> {
        match self {
            Self::Mcp => app::mcp::serve(),
            Self::DryRun(options) => app::dry_run::run(options),
            Self::Quit => app::leaving::quit(),
            Self::ForgetPasswords => app::leaving::forget_passwords(),
        }
    }
}

/// The program `letter`.
pub fn window() -> ExitCode {
    // Before anything else: this may be the helper that translates.
    if translation::is_helper() {
        return letter_translator::translate_lines();
    }
    app::memory::prepare();
    logging::start(if IS_MUTE { logging::file() } else { None });
    let arguments = Arguments::try_parse();
    // Help, mistakes and a dry run are for reading. MCP talks through pipes,
    // which a program without a console has as well.
    let is_for_reading = match &arguments {
        Ok(arguments) => matches!(arguments.command, Some(Command::DryRun(_))),
        Err(_) => true,
    };
    if IS_MUTE && is_for_reading {
        match neighbour("letter-cli").and_then(|mut it| it.env(OWN_CONSOLE, "1").status()) {
            Ok(status) if status.success() => return ExitCode::SUCCESS,
            Ok(_) => return ExitCode::FAILURE,
            // Without it a dry run still leaves its report.
            Err(error) => tracing::error!(%error, "letter-cli does not start"),
        }
    }
    let arguments = arguments.unwrap_or_else(|error| error.exit());
    let result = match arguments.command {
        Some(command) => command.run(),
        None if arguments.demo => app::launch::run_demo(
            arguments.language,
            arguments.theme,
            arguments.tour,
            arguments.link,
        ),
        None => app::launch::run(arguments.background, arguments.link),
    };
    told(result.inspect_err(|error| {
        if IS_MUTE {
            tracing::error!("Letter ends: {error:?}");
        }
    }))
}

/// The program `letter-cli`.
pub fn console() -> ExitCode {
    app::memory::prepare();
    logging::start(None);
    let code = match Arguments::try_parse() {
        Ok(Arguments {
            command: Some(command),
            ..
        }) => told(command.run()),
        // Only the other program has a window.
        Ok(_) => told(neighbour("letter").and_then(|mut it| it.spawn()).map(drop)),
        Err(error) => {
            // A closed output is no error.
            let _closed = error.print();
            ExitCode::from(u8::try_from(error.exit_code()).unwrap_or(1))
        }
    };
    if env::var_os(OWN_CONSOLE).is_some() && stdin().is_terminal() {
        eprintln!("\n{}", t!("dry_run.console.close"));
        let _closed = stdin().read_line(&mut String::new());
    }
    code
}

/// The other program, which lies in the same folder, with the same arguments.
fn neighbour(name: &str) -> std::io::Result<process::Command> {
    let program: PathBuf =
        env::current_exe()?.with_file_name(format!("{name}{}", env::consts::EXE_SUFFIX));
    let mut command = process::Command::new(program);
    command.args(env::args_os().skip(1));
    Ok(command)
}

fn told<E: Into<anyhow::Error>>(result: Result<(), E>) -> ExitCode {
    match result.map_err(Into::into) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:?}");
            ExitCode::FAILURE
        }
    }
}
