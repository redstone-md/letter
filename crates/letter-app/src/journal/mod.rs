//! What was done, by whom and why, and its way back.

mod entry;
mod insides;
mod page;
mod reader;
mod section;
mod state;
#[cfg(test)]
mod tests;
mod words;

use gpui::{AnyView, App, Context, Div, Entity, actions, prelude::*};

use self::{page::JournalPage, section::JournalSection};
use crate::{
    areas::{Area, AreaPage, AreaView, bind_letters},
    command::{Command, Group, always},
    session::{Page, Session},
    settings::Category,
    shared::ui::IconName,
    workspace::Workspace,
};

pub const JOURNAL: AreaPage = AreaPage("journal");

actions!(journal, [ShowJournal]);

pub struct JournalArea;

impl Area for JournalArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("g j", Box::new(ShowJournal))], cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        Workspace::on::<ShowJournal>(root, |it, cx| it.go_to(Page::Area(JOURNAL), cx), cx)
    }

    fn pages(&self) -> &'static [AreaPage] {
        &[JOURNAL]
    }

    fn build(&self, _: AreaPage, session: &Entity<Session>, cx: &mut App) -> Option<AreaView> {
        let page = cx.new(|cx| JournalPage::new(session.clone(), cx));
        Some(AreaView::new(page))
    }

    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<(Category, AnyView)> {
        let section = cx.new(|cx| JournalSection::new(session.clone(), cx));
        Some((Category::Sorting, section.into()))
    }

    fn commands(&self) -> &'static [Command] {
        static JOURNAL: [Command; 1] = [Command {
            name: "journal.title",
            terms: "journal.terms",
            symbol: IconName::History,
            group: Group::Go,
            action: || Box::new(ShowJournal),
            hindrance: always,
        }];
        &JOURNAL
    }

    fn places(&self) -> &'static [(&'static str, &'static str)] {
        &[("J", "journal.title")]
    }

    fn step(&self, forward: bool, session: &mut Session, cx: &mut Context<Session>) {
        session.step_journal(forward, cx);
    }

    fn open_current(&self, session: &mut Session, cx: &mut Context<Session>) {
        session.open_journal_entry(cx);
    }
}
