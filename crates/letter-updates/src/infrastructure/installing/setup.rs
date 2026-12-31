use std::{path::Path, process::Command};

use super::Handover;
use crate::domain::error::UpdateError;

/// The setup works without a window and a question.
const SILENTLY: [&str; 4] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/CLOSEAPPLICATIONS",
];

/// Starts the setup program, which asks the running Letter to end with
/// `letter quit` and starts it again only when Letter did so. So Letter must not
/// end before it is asked. Whoever is still here after the setup knows that it
/// failed. When it fails later, only the next start can tell, by what
/// [`Updates::hold`](crate::Updates::hold) wrote down.
pub(super) fn run(setup: &Path) -> Result<Handover, UpdateError> {
    let status = Command::new(setup)
        .args(SILENTLY)
        .status()
        .map_err(UpdateError::NotStarted)?;
    if status.success() {
        return Ok(Handover::End);
    }
    Err(UpdateError::Tool {
        program: "the setup program",
        reason: status.to_string(),
    })
}
