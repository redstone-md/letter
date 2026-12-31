//! The settings page: appearance, mail, modules, accounts and the program itself.

mod about;
mod appearance;
pub mod data;
mod deciding;
mod language;
mod licences;
mod modules;
mod notifications;
mod organisations;
mod page;
pub mod programs;
mod replies;
pub mod row;
pub mod sending;
mod start_date;
mod times;
pub mod updates;

pub use deciding::how_letter_decides;
pub use page::SettingsPage;
pub use start_date::{parse as parse_day, words as day_words};
