//! Writing a letter, and the unfinished ones.

mod drafts;
mod drafts_page;
mod editor;
mod opening;
mod original;
mod sheet;

use gpui::{App, Context, Div, Entity, KeyBinding, Pixels, actions, prelude::*, px};

pub use editor::Composer;

use self::drafts_page::DraftsPage;
use crate::{
    areas::{Area, AreaPage, AreaView, bind_letters},
    command::{Command, Group, always},
    mail::answer,
    session::{Page, Session},
    shared::{
        keys::main_key,
        ui::{IconName, text_field::Submit},
    },
    workspace::Workspace,
};

/// Of the corners of the sheet.
pub const RADIUS: Pixels = px(12.);
pub const DRAFTS: AreaPage = AreaPage("drafts");

actions!(writing, [ShowDrafts]);

/// Of the sheet of a letter.
const CONTEXT: &str = "Composer";

pub struct WritingArea;

impl Area for WritingArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("g d", Box::new(ShowDrafts))], cx);
        // Also from a button or a chip.
        cx.bind_keys(
            [CONTEXT, answer::CONTEXT]
                .map(|context| KeyBinding::new(main_key!("enter"), Submit, Some(context))),
        );
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        Workspace::on::<ShowDrafts>(root, |it, cx| it.go_to(Page::Area(DRAFTS), cx), cx)
    }

    fn pages(&self) -> &'static [AreaPage] {
        &[DRAFTS]
    }

    fn build(&self, _: AreaPage, session: &Entity<Session>, cx: &mut App) -> Option<AreaView> {
        let page = cx.new(|cx| DraftsPage::new(session.clone(), cx));
        Some(AreaView::new(page))
    }

    fn commands(&self) -> &'static [Command] {
        static DRAFTS: [Command; 1] = [Command {
            name: "keys.drafts",
            terms: "command.terms.drafts",
            symbol: IconName::Draft,
            group: Group::Go,
            action: || Box::new(ShowDrafts),
            hindrance: always,
        }];
        &DRAFTS
    }

    fn places(&self) -> &'static [(&'static str, &'static str)] {
        &[("D", "keys.drafts")]
    }

    fn step(&self, forward: bool, session: &mut Session, cx: &mut Context<Session>) {
        session.step_drafts(forward, cx);
    }

    fn open_current(&self, session: &mut Session, cx: &mut Context<Session>) {
        if let Some(index) = session.draft_cursor() {
            session.open_draft_at(index, cx);
        }
    }
}
