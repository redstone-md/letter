//! Puts a downloaded version in the place of the running one, as far as Letter
//! may do that on this system.

mod found;
mod mac_app;
mod mac_tools;
mod setup;

use std::path::PathBuf;

use self::{mac_app::MacApp, mac_tools::SystemTools};
use crate::{
    application::updates::CompleteFile,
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

/// Takes the file that [`Updates::ready`](crate::Updates::ready) has just
/// checked. It may take a while and belongs on a thread for that. When it
/// fails, the running version stays as it is.
pub fn install(file: &CompleteFile, installation: Installation) -> Result<Handover, UpdateError> {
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
