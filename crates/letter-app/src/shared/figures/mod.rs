//! Pictures made of numbers: the shelf below Now and the pile of the first
//! look. Drawn with quads and projected faces, because GPUI has no shaders of
//! its own. Nothing here moves by itself: a figure at rest draws no frame.

mod faces;
mod flat_stack;
mod glide;
mod level;
mod shelf;
mod space;
#[expect(dead_code, reason = "the first look of package 1.12 shows the pile")]
mod stack;
mod tones;

pub use flat_stack::{FirstLookStack, StackGroup};
pub use level::Level;
pub use shelf::{Shelf, ShelfMark, ShelfMotion, ShelfPlace, shelf_drawing};
#[expect(
    unused_imports,
    reason = "the first look of package 1.12 shows the pile"
)]
pub use stack::{Pile, PileEvent, PileFacts, PileGroup};
