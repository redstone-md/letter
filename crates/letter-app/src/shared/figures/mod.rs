//! Pictures made of numbers: the shelf below Now and the pile of the first
//! look. Drawn with quads and projected faces, because GPUI has no shaders of
//! its own. Nothing here moves by itself: a figure at rest draws no frame.

mod faces;
mod glide;
mod level;
mod parting;
mod shelf;
mod space;
mod stack;
mod tones;

pub use faces::{Faces, face, shade};
pub use level::Level;
pub use parting::parting;
pub use shelf::{Shelf, ShelfMark, ShelfMotion, ShelfPlace, shelf_drawing};
pub use space::{Camera, Spot};
pub use stack::{Pile, PileEvent, PileFacts, PileGroup};
