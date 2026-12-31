//! What of the first minutes can be had again later: the tour and the setting
//! up, as commands.

use gpui::{AnyView, App, Context, Div, Entity, FocusHandle, Window, actions, prelude::*};

use super::{keys, tour::Tour};
use crate::{
    areas::Area,
    command::{Command, always, commands},
    session::Session,
    workspace::Workspace,
};

actions!(welcome, [SetUpAgain, TakeTour]);

pub struct WelcomeArea;

static COMMANDS: [Command; 2] = commands! {
    Program: "welcome.tour.take", "tour", Sparkles, crate::welcome::TakeTour, always;
    Program: "welcome.again.setup", "setup", Settings, crate::welcome::SetUpAgain, can_set_up;
};

fn can_set_up(session: &Session) -> Option<&'static str> {
    session.is_example().then_some("welcome.guide.demo")
}

impl Area for WelcomeArea {
    fn bind_keys(&self, cx: &mut App) {
        keys::bind_keys(cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        let root = Workspace::on::<TakeTour>(root, Session::start_example, cx);
        let root = Workspace::on::<super::tour::EndTour>(root, Session::end_tour, cx);
        Workspace::on::<SetUpAgain>(root, Session::set_up_again, cx)
    }

    fn commands(&self) -> &'static [Command] {
        &COMMANDS
    }

    fn overlay(
        &self,
        session: &Entity<Session>,
        _home: &FocusHandle,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let session = session.clone();
        Some(cx.new(|cx| Tour::new(session, cx)).into())
    }
}
