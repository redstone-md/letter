//! Repeated mail put together: what machines report about each thing, and
//! newsletters. Here the user sees what is quiet, and ends it (section 7.6).

mod bars;
mod columns;
mod detail;
mod group;
mod others;
mod page;
mod row;
mod state;
mod words;

use gpui::{App, Context, Div, Entity, actions, prelude::*};
use letter_mail::MessageId;

use self::page::GroupsPage;
pub use self::state::Tab;
use crate::{
    areas::{Area, AreaPage, AreaView, bind_letters},
    command::{Command, always, commands},
    session::{Page, Session},
    workspace::{OpenCurrent, StayVisible, Workspace},
};

pub const GROUPS: AreaPage = AreaPage("groups");

actions!(groups, [ShowGroups]);

/// The buttons below the list run the same acts.
fn on_group(session: &Session) -> Option<&'static str> {
    let is_missing = GroupsArea.current_group(session).is_empty() || session.page != GROUPS_PAGE;
    is_missing.then_some("command.needs.group")
}

const GROUPS_PAGE: Page = Page::Area(GROUPS);

pub struct GroupsArea;

impl Area for GroupsArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("g q", Box::new(ShowGroups))], cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        Workspace::on::<ShowGroups>(root, |it, cx| it.show_groups(None, cx), cx)
    }

    fn pages(&self) -> &'static [AreaPage] {
        &[GROUPS]
    }

    fn build(&self, _: AreaPage, session: &Entity<Session>, cx: &mut App) -> Option<AreaView> {
        let page = cx.new(|cx| GroupsPage::new(session.clone(), cx));
        Some(AreaView::new(page))
    }

    fn commands(&self) -> &'static [Command] {
        static OF_GROUPS: [Command; 3] = commands! {
            Decide: "groups.keep_visible", "stay_visible", Eye, StayVisible, on_group;
            Lists: "groups.open_newest", "open", Mail, OpenCurrent, on_group;
            Go: "groups.place", "groups", Layers, ShowGroups, always;
        };
        &OF_GROUPS
    }

    fn places(&self) -> &'static [(&'static str, &'static str)] {
        &[("Q", "groups.place")]
    }

    fn step(&self, forward: bool, session: &mut Session, cx: &mut Context<Session>) {
        session.step_group(forward, cx);
    }

    fn open_current(&self, session: &mut Session, cx: &mut Context<Session>) {
        if let Some(newest) = self.current_group(session).first().copied() {
            session.open_message(newest, cx);
        }
    }

    fn current_group(&self, session: &Session) -> Vec<MessageId> {
        if session.mail.is_reading {
            return Vec::new();
        }
        let state = session.area::<state::GroupsState>();
        let group = state.and_then(state::GroupsState::current);
        group.map_or_else(Vec::new, |group| group.voices())
    }

    fn mail_changed(&self, session: &mut Session, cx: &mut Context<Session>) {
        session.renew_groups(cx);
    }
}
