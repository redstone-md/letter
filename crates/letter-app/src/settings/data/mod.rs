//! "Your data": exports, imports, copies, and the way back to one.

mod access;
mod back;
mod copies;
mod import;
mod preview;
mod section;
mod sheet;
mod words;

use gpui::{AnyView, App, Entity, FocusHandle, Window, prelude::*};

pub use self::words::fault_words;
use self::{section::DataSection, sheet::DataSheet};
use crate::{areas::Area, session::Session, settings::Category};

pub struct DataArea;

impl Area for DataArea {
    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<(Category, AnyView)> {
        let section = cx.new(|cx| DataSection::new(session.clone(), cx));
        Some((Category::Data, section.into()))
    }

    fn overlay(
        &self,
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let sheet = cx.new(|cx| DataSheet::new(session.clone(), home.clone(), window, cx));
        Some(sheet.into())
    }
}
