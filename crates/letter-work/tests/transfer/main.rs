//! Everything of one computer in one file, and the same on another one. All
//! mail and all people are invented.

mod computer;
mod consent;
mod folder;
mod hostile;
mod layouts;
mod lived_in;
#[path = "../ports/support.rs"]
#[expect(dead_code, reason = "shared with the tests of the ports")]
mod mail;
mod merging;
#[path = "../support/layouts.rs"]
mod old_files;
mod round_trip;
mod together;
mod writing;
