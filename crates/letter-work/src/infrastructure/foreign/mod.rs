//! Data that came from outside, made into data of our own before anything here
//! hears of it.

mod check;
mod letters;
mod rebuild;

pub(crate) use self::{
    letters::{Letters, name_in},
    rebuild::{rebuild, tables},
};
