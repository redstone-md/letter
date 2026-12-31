use std::env::consts;

use semver::Version;

/// How this Letter came onto the computer. A new version comes the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installation {
    /// By the setup program of Windows.
    Setup,
    /// Unpacked from a zip.
    WindowsFolder,
    /// `Letter.app`.
    MacApp,
    /// A package of Debian, Ubuntu and their relatives.
    DebianPackage,
    /// Unpacked from a tar.gz.
    LinuxFolder,
}

impl Installation {
    /// The file of a version that fits this installation, by the names that
    /// `.github/workflows/release.yml` gives.
    pub fn file_of(self, version: &Version) -> String {
        let (system, ending) = match self {
            Self::Setup => ("windows", "-setup.exe"),
            Self::WindowsFolder => ("windows", ".zip"),
            Self::MacApp => ("macos", ".dmg"),
            Self::DebianPackage => ("linux", ".deb"),
            Self::LinuxFolder => ("linux", ".tar.gz"),
        };
        format!("letter-{version}-{system}-{}{ending}", processor())
    }

    /// Whether Letter can put the new version in place of itself.
    pub fn is_replaced_by_letter(self) -> bool {
        matches!(self, Self::Setup | Self::MacApp)
    }
}

fn processor() -> &'static str {
    match consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    }
}
