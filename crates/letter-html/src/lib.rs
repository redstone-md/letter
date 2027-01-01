//! Draws the HTML of a message into pictures. No scripts, forms or frames, and
//! no network unless the caller hands over a loader for remote pictures.

mod canvas;
mod document;
mod engine;
mod extent;
mod guesses;
mod hidden;
mod limits;
mod lines;
mod links;
mod long_words;
mod look;
mod marks;
mod outline;
mod page;
mod passages;
mod patience;
mod phrase;
mod quotes;
mod remote;
mod resources;
mod shown;
mod surroundings;
mod threads;
mod worker;

pub use engine::PageEngine;
pub use look::{Look, PageColors};
pub use outline::{Outline, OutlineItem, OutlineKind};
pub use page::{Area, Found, Mark, Page, PageEvent, PageSource, Pointer, Tile};
pub use passages::{NewWords, Passage};
pub use phrase::Phrase;
pub use remote::RemotePictures;
pub use resources::{PictureHandler, PictureLoader};
