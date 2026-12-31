//! What the form of a mail says, in whatever language it is written: a zero
//! behind a debt, quotation marks around a threat, the log of a program.

mod addresses;
mod amounts;
mod faults;
mod quotation;

pub(super) use addresses::{host_names, names_address, names_domain, names_one_thing};
pub(super) use amounts::is_zero_owed;
pub(super) use faults::{fault, is_marked_over, prepare};
pub(super) use quotation::is_cited;
