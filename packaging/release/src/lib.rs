//! Signs the checksums of a release of Letter, for programs that were built
//! with a key. Works on files of this computer only and publishes nothing.

mod error;
mod key_file;
mod release;

pub use error::ReleaseError;
pub use key_file::KeyFile;
pub use release::ReleaseFolder;
