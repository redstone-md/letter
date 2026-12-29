//! Describes and signs a release of Letter, so that `letter-updates` believes it.
//! Works on files of this computer only and publishes nothing.

mod error;
mod key_file;
mod release;

pub use error::ReleaseError;
pub use key_file::KeyFile;
pub use release::{Checked, NewRelease, ReleaseFolder};
