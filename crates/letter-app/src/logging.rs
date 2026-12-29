//! Where the program writes what went wrong.

use std::{
    fs::{self, File, OpenOptions},
    io::{Write, stderr},
    panic,
    path::PathBuf,
    sync::Mutex,
};

use letter_core::AppPaths;
use tracing::Level;
use tracing_subscriber::{EnvFilter, Layer, filter::filter_fn, fmt, prelude::*, registry};

/// These write out what they send, passwords and tokens among it.
const TALKATIVE: [&str; 7] = [
    "async_imap",
    "lettre",
    "h2",
    "hyper",
    "hyper_util",
    "reqwest",
    "zbus",
];
/// The file begins anew when it has grown to this size.
const LONGEST: u64 = 1024 * 1024;

/// Standard output belongs to the MCP protocol, so logs go to stderr, or to
/// `file` when the program has nobody who could read that.
pub fn start(file: Option<PathBuf>) {
    let filter = EnvFilter::try_from_env("LETTER_LOG").unwrap_or_else(|_| "warn".into());
    let file = file.and_then(|path| match open(&path) {
        Ok(file) => Some(file),
        Err(error) => {
            let _nobody = writeln!(stderr(), "{}: {error}", path.display());
            None
        }
    });
    let discreet = filter_fn(|event| may_be_told(event.target(), *event.level()));
    let layer = match file {
        Some(file) => fmt::layer()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .boxed(),
        None => fmt::layer().with_writer(stderr).boxed(),
    };
    registry()
        .with(layer.with_filter(discreet))
        .with(filter)
        .init();
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |fault| {
        tracing::error!(%fault, "Letter stops");
        before(fault);
    }));
}

/// The log of a program without a console, in the folder of its data.
pub fn file() -> Option<PathBuf> {
    let paths = AppPaths::discover().ok()?;
    Some(paths.data_dir().join("letter.log"))
}

fn open(path: &PathBuf) -> std::io::Result<File> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let is_long = fs::metadata(path).is_ok_and(|file| file.len() > LONGEST);
    let mut options = OpenOptions::new();
    if is_long {
        options.write(true).truncate(true);
    } else {
        options.append(true);
    }
    options.create(true).open(path)
}

/// Whatever `LETTER_LOG` asks for, no password may stand in a log.
fn may_be_told(target: &str, level: Level) -> bool {
    let name = target.split("::").next().unwrap_or(target);
    level <= Level::INFO || !TALKATIVE.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_to_a_server_is_never_logged() {
        assert!(!may_be_told("async_imap::imap_stream", Level::TRACE));
        assert!(!may_be_told("hyper_util::client", Level::DEBUG));
        assert!(may_be_told("async_imap::client", Level::WARN));
        assert!(may_be_told("letter_mail::application::sync", Level::TRACE));
    }
}
