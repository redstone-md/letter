//! The sheet "What is new".

use std::sync::Arc;

use gpui::Context;
use letter_updates::Version;

use crate::{session::Session, updates::Notes};

/// What the sheet shows. It stays after the sheet was closed, so that it can
/// leave.
#[derive(Default)]
pub struct News {
    pub is_open: bool,
    pub shown: Option<(Version, Arc<Notes>)>,
}

impl Session {
    /// Of the version that is offered.
    pub fn show_offered_news(&mut self, cx: &mut Context<Self>) {
        if let Some(offer) = &self.updates.offer {
            let notes = Notes::read(offer.notes());
            self.show_news(offer.version().clone(), notes, cx);
        }
    }

    /// Of the version that runs since this start.
    pub fn show_arrived_news(&mut self, cx: &mut Context<Self>) {
        if let Some(arrived) = &self.updates.arrived {
            let notes = Notes::read(&arrived.notes);
            self.show_news(arrived.version.clone(), notes, cx);
        }
    }

    fn show_news(&mut self, version: Version, notes: Notes, cx: &mut Context<Self>) {
        self.updates.news = News {
            is_open: true,
            shown: Some((version, Arc::new(notes))),
        };
        cx.notify();
    }

    pub fn close_news(&mut self, cx: &mut Context<Self>) {
        self.updates.news.is_open = false;
        cx.notify();
    }
}
