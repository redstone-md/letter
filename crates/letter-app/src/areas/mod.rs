//! Parts of the program that bring their own pages, keys, words and state. Each
//! stands in a module of its own, and only the list below knows them all.

mod keys;
mod state;
mod view;

use gpui::{AnyView, App, Context, Div, Entity, FocusHandle, Window};
use letter_mail::MessageId;

pub use keys::bind_letters;
pub use state::AreaStates;
pub use view::{AreaView, Scrolled};

use crate::{
    at_hand, attention, bulk,
    command::{self, Command},
    journal, mail,
    session::{Page, Session},
    settings::{self, Category},
    translation, updates, welcome,
    workspace::Workspace,
};

/// A page of an area. Two pages of the same name are the same page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AreaPage(pub &'static str);

/// Everything has a default, so an area says only what it has.
pub trait Area: Sync {
    /// Its shortcuts. Those of the window are bound later and win.
    fn bind_keys(&self, _cx: &mut App) {}

    /// Adds listeners for its actions to the root of the window, with
    /// `Workspace::on` or `cx.listener`.
    fn listen(&self, root: Div, _cx: &mut Context<Workspace>) -> Div {
        root
    }

    fn pages(&self) -> &'static [AreaPage] {
        &[]
    }

    /// Builds one of `pages`, when it is shown for the first time.
    fn build(
        &self,
        _page: AreaPage,
        _session: &Entity<Session>,
        _cx: &mut App,
    ) -> Option<AreaView> {
        None
    }

    /// What floats above the window. It is built with the window and draws
    /// nothing while it is closed. Whoever closes it gives the focus to `home`.
    fn overlay(
        &self,
        _session: &Entity<Session>,
        _home: &FocusHandle,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<AnyView> {
        None
    }

    /// Its part of the settings page, and where that belongs.
    fn settings(&self, _session: &Entity<Session>, _cx: &mut App) -> Option<(Category, AnyView)> {
        None
    }

    /// Its actions for the command field and the list of keys.
    fn commands(&self) -> &'static [Command] {
        &[]
    }

    /// Letters after G and where they lead, as the name of a text.
    fn places(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// J and K, or the arrows, on one of `pages`.
    fn step(&self, _forward: bool, _session: &mut Session, _cx: &mut Context<Session>) {}

    /// Enter on one of `pages`.
    fn open_current(&self, _session: &mut Session, _cx: &mut Context<Session>) {}

    /// The mail that keys act on, on one of `pages`.
    fn current_message(&self, _session: &Session) -> Option<MessageId> {
        None
    }

    /// On one of `pages`: the newest mail of each text in a line that stands for
    /// many, the newest first. Only decisions about all mail like it may use it.
    fn current_group(&self, _session: &Session) -> Vec<MessageId> {
        Vec::new()
    }

    /// Mail came or was decided about, whatever page is shown.
    fn mail_changed(&self, _session: &mut Session, _cx: &mut Context<Session>) {}
}

/// Later ones float above earlier ones.
pub const ALL: [&dyn Area; 15] = [
    &at_hand::AtHandArea,
    &mail::list::ListArea,
    &mail::ReaderArea,
    &mail::composer::WritingArea,
    &mail::groups::GroupsArea,
    &attention::quiet_preview::QuietArea,
    &bulk::BulkArea,
    &journal::JournalArea,
    &translation::TranslationArea,
    &settings::sending::SendingArea,
    &settings::programs::ProgramsArea,
    &settings::data::DataArea,
    &updates::UpdatesArea,
    &command::CommandArea,
    &welcome::WelcomeArea,
];

/// The area whose page is on the screen.
pub fn of(page: Page) -> Option<&'static dyn Area> {
    let Page::Area(page) = page else {
        return None;
    };
    ALL.into_iter().find(|area| area.pages().contains(&page))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn no_two_areas_claim_a_page_or_a_letter() {
        let pages: Vec<_> = ALL.iter().flat_map(|area| area.pages()).collect();
        let letters: Vec<_> = ALL.iter().flat_map(|area| area.places()).collect();
        let letters: Vec<_> = letters.into_iter().map(|(letter, _)| letter).collect();
        assert_eq!(pages.iter().collect::<HashSet<_>>().len(), pages.len());
        assert_eq!(letters.iter().collect::<HashSet<_>>().len(), letters.len());
    }
}
