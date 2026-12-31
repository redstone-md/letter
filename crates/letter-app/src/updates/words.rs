use letter_updates::{Installation, SourceError, UpdateError};
use rust_i18n::t;

use crate::session::updates::Obstacle;

/// Technical details are in the log only.
pub fn fault_words(fault: &UpdateError) -> String {
    match fault {
        UpdateError::NotSigned | UpdateError::Changed { .. } | UpdateError::WrongContent(_) => {
            t!("updates.fault.not_a_release")
        }
        UpdateError::Older { .. } => t!("updates.fault.older"),
        UpdateError::NoFile { version } => t!("updates.fault.no_file", version = version),
        UpdateError::Incomplete { .. } => t!("updates.fault.incomplete"),
        UpdateError::State(error) => t!("updates.fault.disk", path = error.path().display()),
        UpdateError::Disk { path, .. } => t!("updates.fault.disk", path = path.display()),
        UpdateError::NotStarted(_) => t!("updates.fault.not_started"),
        UpdateError::Gone { .. } => t!("updates.fault.gone"),
        UpdateError::NotPlaced { .. } | UpdateError::Tool { .. } => {
            t!("updates.fault.not_installed")
        }
        UpdateError::Source(SourceError::Unreachable(_)) => t!("updates.fault.unreachable"),
        UpdateError::Source(SourceError::Busy { .. }) => t!("updates.fault.busy"),
        UpdateError::Source(_) | UpdateError::InvalidKey(_) => t!("updates.fault.server"),
    }
    .into_owned()
}

pub fn obstacle_words(obstacle: Obstacle) -> String {
    match obstacle {
        Obstacle::Letter => t!("updates.first.letter"),
        Obstacle::Changes => t!("updates.first.changes"),
        Obstacle::Data => t!("updates.first.data"),
    }
    .into_owned()
}

/// What the user does with the file, and the button for it.
pub fn ready_words(installation: Installation) -> [String; 2] {
    match installation {
        Installation::Setup | Installation::MacApp => {
            [t!("updates.ready.restart"), t!("updates.act.restart")]
        }
        Installation::DebianPackage => [t!("updates.ready.package"), t!("updates.act.open")],
        Installation::WindowsFolder | Installation::LinuxFolder => {
            [t!("updates.ready.folder"), t!("updates.act.show")]
        }
    }
    .map(|words| words.into_owned())
}

/// After the system has opened the file.
pub fn opened_words(installation: Installation) -> String {
    match installation {
        Installation::MacApp => t!("updates.opened.image"),
        _ => t!("updates.opened.package"),
    }
    .into_owned()
}
