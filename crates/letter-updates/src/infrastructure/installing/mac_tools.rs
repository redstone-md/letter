use std::{ffi::OsStr, path::Path, process::Command};

use crate::domain::error::UpdateError;

/// What macOS does for the exchange of an application.
pub(super) trait MacTools {
    fn mount(&self, image: &Path, place: &Path) -> Result<(), UpdateError>;
    fn unmount(&self, place: &Path) -> Result<(), UpdateError>;
    /// With its links, rights and attributes, which belong to the signature.
    fn copy(&self, from: &Path, to: &Path) -> Result<(), UpdateError>;
    /// Whether nothing in the application was changed since it was signed.
    fn check_seal(&self, app: &Path) -> Result<(), UpdateError>;
    /// A value of its `Info.plist`.
    fn fact(&self, app: &Path, key: &str) -> Result<String, UpdateError>;
}

/// The programs of macOS, by their full path.
pub(super) struct SystemTools;

impl MacTools for SystemTools {
    fn mount(&self, image: &Path, place: &Path) -> Result<(), UpdateError> {
        let quiet = ["attach", "-nobrowse", "-readonly", "-noautoopen"].map(OsStr::new);
        let place = [OsStr::new("-mountpoint"), place.as_os_str()];
        let image = [image.as_os_str()];
        run(
            "/usr/bin/hdiutil",
            quiet.into_iter().chain(place).chain(image),
        )
        .map(drop)
    }

    fn unmount(&self, place: &Path) -> Result<(), UpdateError> {
        let arguments = [
            OsStr::new("detach"),
            OsStr::new("-force"),
            place.as_os_str(),
        ];
        run("/usr/bin/hdiutil", arguments).map(drop)
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<(), UpdateError> {
        run("/usr/bin/ditto", [from, to]).map(drop)
    }

    fn check_seal(&self, app: &Path) -> Result<(), UpdateError> {
        let arguments = ["--verify", "--deep", "--strict"].map(OsStr::new);
        run(
            "/usr/bin/codesign",
            arguments.into_iter().chain([app.as_os_str()]),
        )
        .map(drop)
    }

    fn fact(&self, app: &Path, key: &str) -> Result<String, UpdateError> {
        let list = app.join("Contents/Info.plist");
        let arguments = ["-extract", key, "raw", "-o", "-"].map(OsStr::new);
        let said = run(
            "/usr/bin/plutil",
            arguments.into_iter().chain([list.as_os_str()]),
        )?;
        Ok(said.trim().to_owned())
    }
}

/// Runs a program to its end and gives what it said.
fn run(
    program: &'static str,
    arguments: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<String, UpdateError> {
    let failed = |reason: String| UpdateError::Tool { program, reason };
    let output = Command::new(program)
        .args(arguments)
        .output()
        .map_err(|error| failed(error.to_string()))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(failed(format!("{}, {}", output.status, said.trim())));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
