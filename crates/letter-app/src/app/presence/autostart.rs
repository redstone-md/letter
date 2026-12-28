//! Starting with the computer, without a window.

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use letter_core::AppPaths;

use super::APP_NAME;

/// The argument of `main` for a start without a window.
const BACKGROUND: &str = "--background";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Autostart {
    /// Not asked yet.
    #[default]
    Unknown,
    On,
    Off,
    /// The settings of the desktop hold the entry back.
    SwitchedOff,
    /// A portable Letter would start with another mailbox.
    Portable,
    Failed,
}

/// Asks the system. Files and the registry are read, so not on the thread of
/// the interface.
pub fn read() -> Autostart {
    if AppPaths::is_portable() {
        return Autostart::Portable;
    }
    let state = entry().and_then(|entry| {
        Ok(match entry.is_enabled()? {
            true if switched_off() => Autostart::SwitchedOff,
            true => Autostart::On,
            false => Autostart::Off,
        })
    });
    state.unwrap_or_else(|error| {
        tracing::warn!(%error, "whether Letter starts with the computer is unknown");
        Autostart::Failed
    })
}

/// Writes or removes the entry, also one that the desktop holds back: the user
/// has just asked for it. Returns what is true afterwards.
pub fn set(on: bool) -> anyhow::Result<Autostart> {
    if AppPaths::is_portable() {
        return Ok(Autostart::Portable);
    }
    let entry = entry()?;
    if on {
        entry.enable()?;
    } else if entry.is_enabled()? {
        entry.disable()?;
    }
    Ok(read())
}

/// Letter may lie somewhere else after an update.
pub fn renew() {
    let renewed = (read() == Autostart::On).then(|| set(true));
    if let Some(Err(error)) = renewed {
        tracing::warn!(%error, "the start with the computer was not renewed");
    }
}

fn entry() -> anyhow::Result<AutoLaunch> {
    // The running file lies in a mounted image that is gone after the end.
    let image = std::env::var_os("APPIMAGE").filter(|_| cfg!(target_os = "linux"));
    let program = match image {
        Some(image) => image.into(),
        None => std::env::current_exe()?,
    };
    let program = program.to_string_lossy();
    let mut builder = AutoLaunchBuilder::new();
    builder.set_app_name(APP_NAME).set_args(&[BACKGROUND]);
    if cfg!(target_os = "linux") {
        builder.set_app_path(&quoted(&program));
    } else {
        builder.set_app_path(&program);
    }
    #[cfg(windows)]
    builder.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
    #[cfg(target_os = "macos")]
    builder.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
    Ok(builder.build()?)
}

/// A path as the `Exec` line of a desktop entry takes it, where a space ends a
/// word and a percent sign begins a field.
fn quoted(path: &str) -> String {
    let mut text = String::from("\"");
    for letter in path.chars() {
        match letter {
            '\\' => text.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                text.push_str(r"\\");
                text.push(letter);
            }
            '%' => text.push_str("%%"),
            _ => text.push(letter),
        }
    }
    text.push('"');
    text
}

/// Desktops on Linux keep the file and add a line, which the library does not
/// look for.
fn switched_off() -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let Some(home) = std::env::home_dir() else {
        return false;
    };
    let file = home.join(format!(".config/autostart/{APP_NAME}.desktop"));
    std::fs::read_to_string(file).is_ok_and(|text| {
        text.lines().any(|line| {
            let line = line.replace(' ', "");
            line == "Hidden=true" || line == "X-GNOME-Autostart-enabled=false"
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_spaces_and_signs_starts_too() {
        assert_eq!(quoted("/opt/My Mail/letter"), "\"/opt/My Mail/letter\"");
        assert_eq!(quoted("/a$b/100%"), r#""/a\\$b/100%%""#);
    }
}
