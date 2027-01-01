//! Mail that came without some of its letters: says so, and shows the words
//! that the user's own mail knows. The words of the sender stay what
//! everything else works with: cases, spam, codes, search, answers.

mod line;
mod look;
mod state;

#[cfg(test)]
mod tests;

pub use line::lost_letters_line;
pub use look::{lacks_in_bubble, lacks_some};
pub use state::{Restorations, with_words};
