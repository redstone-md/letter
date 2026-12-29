use std::sync::{Arc, Mutex, PoisonError};

use blitz_dom::FontContext;

use crate::{patience::Patience, threads::Threads};

/// What all pages share: threads, system fonts and the bundled ones.
pub struct PageEngine {
    pub(crate) threads: Threads,
    pub(crate) patience: Patience,
    bundled: Vec<Vec<u8>>,
    /// Finding system fonts takes a moment, so it waits for the first page.
    context: Mutex<Option<FontContext>>,
}

impl PageEngine {
    pub fn new(bundled: Vec<Vec<u8>>) -> Arc<Self> {
        Arc::new(Self {
            threads: Threads::new(),
            patience: Patience::default(),
            bundled,
            context: Mutex::new(None),
        })
    }

    pub(crate) fn fonts(&self) -> FontContext {
        self.context
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(|| {
                let mut context = FontContext::new();
                for font in &self.bundled {
                    context.collection.register_fonts(font.clone().into(), None);
                }
                context
            })
            .clone()
    }
}
