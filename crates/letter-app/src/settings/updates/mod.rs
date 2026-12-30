//! "Updates": whom Letter asks, what it says there, and what came back.

mod section;
mod words;

use gpui::{AnyView, App, Entity, prelude::*};

use self::section::UpdateSection;
use crate::{areas::Area, session::Session};

pub struct UpdatesArea;

impl Area for UpdatesArea {
    /// Nothing speaks of updates while there is nobody to ask.
    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<AnyView> {
        session.read(cx).update_host()?;
        Some(cx.new(|cx| UpdateSection::new(session.clone(), cx)).into())
    }
}
