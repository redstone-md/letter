//! Puts a downloaded version in the place of the running one, as far as Letter
//! may do that on this system.

mod found;
mod mac_app;
mod mac_tools;
mod setup;

use std::path::PathBuf;

use self::{mac_app::MacApp, mac_tools::SystemTools};
use crate::{
    application::placing::HeldFile,
    domain::{error::UpdateError, installation::Installation},
};

/// What Letter has to do after [`install`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handover {
    /// End. The setup program has done its work.
    End,
    /// End, and start this, which is the new version.
    StartAgain(PathBuf),
    /// Let the system open the file: from there on the user installs.
    Open(PathBuf),
    /// Show the file in its folder.
    Show(PathBuf),
}

/// Takes the file of [`Updates::hold`](crate::Updates::hold). It may take a
/// while. With the setup of Windows it goes on until Letter has ended, so it
/// belongs on a thread that nobody waits for at the end of the program: not on
/// one of the async runtime.
pub fn install(held: &HeldFile, installation: Installation) -> Result<Handover, UpdateError> {
    let file = &held.file;
    match installation {
        Installation::Setup => setup::run(&file.path),
        Installation::MacApp => match MacApp::running() {
            Some(app) => app.replace(file, &SystemTools),
            None => Ok(Handover::Open(file.path.clone())),
        },
        Installation::DebianPackage => Ok(Handover::Open(file.path.clone())),
        Installation::WindowsFolder | Installation::LinuxFolder => {
            Ok(Handover::Show(file.path.clone()))
        }
    }
}
