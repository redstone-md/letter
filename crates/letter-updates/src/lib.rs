//! Finds out whether there is a newer Letter and brings its file.
//!
//! Nothing here is believed because of where it came from. A server only holds
//! files: the description of the newest version must carry a signature of a key
//! that was built into the program, and the file must be the one it names.
//!
//! [`Updates`] is the whole interface. It never installs anything.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    ports::{Body, Clock, SourceError, UpdateSource},
    updates::{Answer, CompleteFile, Setup, Updates},
};
pub use domain::{
    checksum::{Checksum, Hasher},
    description::{DESCRIPTION_FILE, Description, SIGNATURE_FILE},
    error::UpdateError,
    offer::Offer,
    package::Package,
    platform::Platform,
    signature::{SignedDescription, TrustedKeys},
};
pub use infrastructure::{
    address::{InvalidAddress, UpdateAddress},
    http_source::HttpSource,
    system_clock::SystemClock,
};
pub use semver::Version;
