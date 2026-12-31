//! What a mail wants from the user this minute: a code to type in somewhere, or
//! an address to confirm. It lies ready until its time is over, and only when
//! the sender is proven: a stranger's code opens the user's account to him.

mod button;
mod clipboard;
mod last_code;
mod line;
mod offer;

use gpui::{App, Context, Div, actions};

pub use self::{
    button::AtHandButton,
    clipboard::copy_code,
    line::at_hand_line,
    offer::{AtHand, FreshCode, came_at, sender_domain},
};
use crate::{
    areas::{Area, bind_letters},
    command::{Command, always, commands},
    session::Session,
    workspace::Workspace,
};

actions!(at_hand, [CopyLastCode]);

pub struct AtHandArea;

impl Area for AtHandArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("shift-c", Box::new(CopyLastCode))], cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        Workspace::on::<CopyLastCode>(root, Session::copy_last_code, cx)
    }

    fn commands(&self) -> &'static [Command] {
        static OWN: [Command; 1] = commands! {
            Program: "command.do.last_code", "last_code", Key, CopyLastCode, always;
        };
        &OWN
    }
}
