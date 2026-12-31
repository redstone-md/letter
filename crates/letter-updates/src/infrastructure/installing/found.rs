use std::{
    env,
    path::{Path, PathBuf},
};

use crate::domain::installation::Installation;

/// Lies beside the program when the setup of Windows put it there.
const UNINSTALLER: &str = "unins000.exe";
/// The list of files that dpkg keeps for an installed package.
const DEBIAN_LIST: &str = "/var/lib/dpkg/info/letter.list";

impl Installation {
    /// How the running program came onto this computer.
    pub fn current() -> Self {
        let program = env::current_exe().unwrap_or_else(|error| {
            tracing::warn!(%error, "the place of the program is not known");
            PathBuf::new()
        });
        Self::of(env::consts::OS, &program)
    }

    fn of(system: &str, program: &Path) -> Self {
        match system {
            "windows" => {
                let has_setup = |folder: &Path| folder.join(UNINSTALLER).is_file();
                if program.parent().is_some_and(has_setup) {
                    Self::Setup
                } else {
                    Self::WindowsFolder
                }
            }
            "macos" => Self::MacApp,
            _ if program.starts_with("/usr/bin") && Path::new(DEBIAN_LIST).is_file() => {
                Self::DebianPackage
            }
            _ => Self::LinuxFolder,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uninstaller_tells_the_setup_from_a_folder() {
        let home = tempfile::TempDir::new().expect("a folder");
        let program = home.path().join("letter.exe");
        assert_eq!(
            Installation::of("windows", &program),
            Installation::WindowsFolder
        );
        std::fs::write(home.path().join(UNINSTALLER), "").expect("a file");
        assert_eq!(Installation::of("windows", &program), Installation::Setup);
        assert_eq!(
            Installation::of("linux", &program),
            Installation::LinuxFolder
        );
    }
}
