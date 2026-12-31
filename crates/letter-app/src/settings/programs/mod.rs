//! What programs on this computer may read, and what they have read.

mod access_page;
mod section;

use gpui::{AnyView, App, Entity, prelude::*};

use crate::{
    areas::{Area, AreaPage, AreaView},
    session::Session,
    settings::Category,
};
use access_page::AccessPage;
use section::ProgramsSection;

/// One line for each program and day.
pub const ACCESS_LOG: AreaPage = AreaPage("access-log");

pub struct ProgramsArea;

impl Area for ProgramsArea {
    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<(Category, AnyView)> {
        let section = cx.new(|cx| ProgramsSection::new(session.clone(), cx));
        Some((Category::Modules, section.into()))
    }

    fn pages(&self) -> &'static [AreaPage] {
        &[ACCESS_LOG]
    }

    fn build(&self, _: AreaPage, session: &Entity<Session>, cx: &mut App) -> Option<AreaView> {
        let page = cx.new(|cx| AccessPage::new(session.clone(), cx));
        Some(AreaView::new(page))
    }
}
