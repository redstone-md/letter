//! The settings page: its categories at the left, one of them at the right.

mod about;
mod appearance;
mod background;
mod category;
pub mod data;
mod deciding;
mod language;
mod licences;
mod modules;
mod navigation;
mod notifications;
mod organisations;
mod page;
pub mod programs;
mod replies;
pub mod row;
pub mod sending;
mod start_date;
mod times;

pub use category::Category;
pub use deciding::how_letter_decides;
pub use page::SettingsPage;
pub use start_date::{parse as parse_day, words as day_words};
