//! Newer versions of Letter: the line in the window, the part of the settings
//! page, and the sheet with what is new.

mod line;
mod notes;
mod section;
mod sheet;
mod step;
mod words;

use gpui::{AnyView, App, Entity, FocusHandle, Window, prelude::*};

pub use self::{
    line::{has_update_line, update_line},
    notes::Notes,
    step::update_words,
};
use self::{section::UpdateSection, sheet::NewsSheet};
use crate::{areas::Area, session::Session, settings::Category};

pub struct UpdatesArea;

impl Area for UpdatesArea {
    fn overlay(
        &self,
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let sheet = cx.new(|cx| NewsSheet::new(session.clone(), home.clone(), window, cx));
        Some(sheet.into())
    }

    /// Nothing speaks of updates while there is nobody to ask.
    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<(Category, AnyView)> {
        session.read(cx).update_host()?;
        let section = cx.new(|cx| UpdateSection::new(session.clone(), cx));
        Some((Category::General, section.into()))
    }
}
