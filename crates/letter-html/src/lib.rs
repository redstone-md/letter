//! Draws the HTML of a message into pictures. No scripts, forms or frames, and
//! no network unless the caller hands over a loader for remote pictures.

mod canvas;
mod document;
mod fonts;
mod look;
mod page;
mod remote;
mod resources;
mod worker;

pub use fonts::Fonts;
pub use look::{Look, PageColors};
pub use page::{Page, PageEvent, PageSource, Pointer, Tile};
pub use remote::RemotePictures;
pub use resources::{PictureHandler, PictureLoader};
