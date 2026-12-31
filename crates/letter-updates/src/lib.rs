//! Finds out whether there is a newer Letter, brings its file and puts it in
//! place.
//!
//! Releases lie on GitHub. A file counts when the list of releases and the
//! checksums of the release agree on it. A Letter that was built with a key
//! also wants the signature of that key.
//!
//! [`Updates`] finds and brings, [`install`] hands over.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    placing::{HeldFile, Start},
    ports::{Body, Clock, Listing, ReleaseSource, SourceError},
    state::{LATER, is_still_later},
    updates::{Answer, Arrived, CompleteFile, Known, Setup, Updates},
};
pub use domain::{
    checksum::{Checksum, Hasher},
    error::UpdateError,
    installation::Installation,
    offer::Offer,
    release::{Release, ReleaseFile},
    signature::TrustedKeys,
    sums::{SUMS_FILE, SUMS_SIGNATURE_FILE, Sums},
};
pub use infrastructure::{
    github::{GitHub, InvalidRepository, Repository},
    installing::{Handover, install},
    system_clock::SystemClock,
};
pub use semver::Version;
