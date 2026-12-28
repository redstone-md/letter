//! The pile of the first look: all unread mail as one block of sheets. Its
//! length is the number of mails, one part for each group, and the yellow
//! sheets that stand out of it are the ones that may need the user.

mod facts;
mod labels;
mod paint;
mod pose;
mod shape;
mod stage;
mod view;

pub use facts::{PileFacts, PileGroup};
pub use view::{Pile, PileEvent};
