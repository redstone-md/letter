//! What happens to many mails at once: the plan before it, and the line that
//! says how far the servers are.

mod act;
mod asking;
mod plan;
mod progress_line;
mod running;
mod sheet;
mod words;

use gpui::{AnyView, App, Entity, FocusHandle, Window, prelude::*};

pub use act::BulkAct;
pub use progress_line::{again_button, hindrance, pause_button, progress_line};
pub use running::{LARGE, Running};
pub use words::{answered, job_name, progress_words, tally_words};

use self::sheet::PlanSheet;
use crate::{areas::Area, session::Session};

pub struct BulkArea;

impl Area for BulkArea {
    fn bind_keys(&self, cx: &mut App) {
        sheet::bind(cx);
    }

    fn overlay(
        &self,
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyView> {
        let (session, home) = (session.clone(), home.clone());
        Some(
            cx.new(|cx| PlanSheet::new(session, home, window, cx))
                .into(),
        )
    }
}
