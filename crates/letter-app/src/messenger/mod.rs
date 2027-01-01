//! Mail shown the way messengers show it: one chat per person or list.

mod bubble;
mod chat_row;
mod chat_view;
mod opening;
mod pending;
#[cfg(test)]
mod tests;
mod timeline;

pub use chat_row::ChatRow;
pub use chat_view::ChatView;
