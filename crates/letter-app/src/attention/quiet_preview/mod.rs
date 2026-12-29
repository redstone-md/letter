//! Q: what would have become quiet in the last 90 days, shown before the user
//! agrees (section 7.8). Everything is tried with the real rules, so the
//! preview names exactly the mails that go and stay.

mod acts;
pub(crate) mod choice;
mod foot;
mod glance;
mod lines;
mod mails;
mod rows;
mod sheet;
mod state;
mod words;

use gpui::{AnyView, App, Context, Div, Entity, FocusHandle, Window, actions, prelude::*};

pub use state::About;

use self::sheet::QuietSheet;
use crate::{
    areas::{Area, bind_letters},
    command::{Command, commands},
    session::Session,
    workspace::Workspace,
};

actions!(quiet_preview, [MakeQuiet]);

pub struct QuietArea;

impl Area for QuietArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("q", Box::new(MakeQuiet))], cx);
        sheet::bind(cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        Workspace::on::<MakeQuiet>(root, Session::ask_quiet_current, cx)
    }

    fn overlay(
        &self,
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let sheet = cx.new(|cx| QuietSheet::new(session.clone(), home.clone(), window, cx));
        Some(sheet.into())
    }

    fn commands(&self) -> &'static [Command] {
        static QUIET: [Command; 1] = commands! {
            Decide: "act.quiet", "quiet", Bell, MakeQuiet, state::can_be_asked;
        };
        &QUIET
    }
}
