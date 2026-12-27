use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use chrono::Utc;

/// Opening one of these runs it.
const PROGRAMS: &[&str] = &[
    "app",
    "appimage",
    "appref-ms",
    "bat",
    "chm",
    "cmd",
    "com",
    "command",
    "cpl",
    "deb",
    "desktop",
    "dll",
    "dmg",
    "exe",
    "gadget",
    "hta",
    "inf",
    "iso",
    "jar",
    "js",
    "jse",
    "lnk",
    "msc",
    "msi",
    "msix",
    "msp",
    "pif",
    "pkg",
    "ps1",
    "py",
    "rb",
    "reg",
    "rpm",
    "run",
    "scf",
    "scr",
    "sh",
    "terminal",
    "url",
    "vb",
    "vbe",
    "vbs",
    "vhd",
    "vhdx",
    "website",
    "workflow",
    "ws",
    "wsf",
    "wsh",
];

/// Opened files are kept for a while: somebody may have edited one in place.
const KEEP_OPENED: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub fn is_program(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PROGRAMS
                .iter()
                .any(|program| program.eq_ignore_ascii_case(extension))
        })
}

/// Writes a file to be opened by another program, in a folder of its own.
pub fn write_opened(folder: &Path, name: &str, data: &[u8]) -> io::Result<PathBuf> {
    let folder = folder.join(Utc::now().timestamp_micros().to_string());
    write_new(&folder, name, data)
}

/// Writes next to files of the same name: `plan.pdf`, `plan (2).pdf`.
pub fn write_new(folder: &Path, name: &str, data: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let name = Path::new(name);
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let extension = name
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let mut path = folder.join(name);
    for number in 2.. {
        match File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(data)?;
                mark_as_downloaded(&path);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                path = folder.join(format!("{stem} ({number}){extension}"));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(path)
}

/// Writes where the user chose, over a file they agreed to replace.
pub fn write_chosen(path: &Path, data: &[u8]) -> io::Result<()> {
    fs::write(path, data)?;
    mark_as_downloaded(path);
    Ok(())
}

/// Lets Windows warn before running the file and open documents protected.
fn mark_as_downloaded(path: &Path) {
    if cfg!(windows) {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        if let Err(error) = fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n") {
            // Drives without NTFS cannot hold the mark.
            tracing::debug!(%error, "a file has no download mark");
        }
    }
}

pub fn remove_old_opened(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let is_old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|changed| {
                now.duration_since(changed)
                    .is_ok_and(|age| age > KEEP_OPENED)
            });
        if is_old && let Err(error) = fs::remove_dir_all(entry.path()) {
            tracing::debug!(%error, "an opened attachment was not removed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_never_replaces_another_file() {
        let folder = tempfile::tempdir().expect("a folder");

        let names: Vec<_> = [b"1", b"2", b"3"]
            .iter()
            .map(|data| write_new(folder.path(), "plan.pdf", *data).expect("a file"))
            .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .collect();

        assert_eq!(names, ["plan.pdf", "plan (2).pdf", "plan (3).pdf"]);
        let first = fs::read(folder.path().join("plan.pdf")).expect("the first file");
        assert_eq!(first, b"1");
    }
}
