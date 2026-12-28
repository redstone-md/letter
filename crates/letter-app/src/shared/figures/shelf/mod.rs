//! The shelf below Now: every mail since yesterday evening is one sheet, seen
//! from its edge. Its height and its shape say the place. Nothing is left out,
//! so the number of sheets is the proof that nothing got lost.

mod axis;
mod drawing;
mod motion;
mod place;
mod plan;

pub use drawing::{Shelf, shelf_drawing};
pub use motion::ShelfMotion;
pub use place::ShelfPlace;
pub use plan::ShelfMark;
