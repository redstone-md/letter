use std::sync::{Arc, Mutex, PoisonError};

use blitz_dom::FontContext;

/// System fonts plus the bundled ones, shared by all pages.
pub struct Fonts {
    bundled: Vec<Vec<u8>>,
    /// Finding system fonts takes a moment, so it waits for the first page.
    context: Mutex<Option<FontContext>>,
}

impl Fonts {
    pub fn new(bundled: Vec<Vec<u8>>) -> Arc<Self> {
        Arc::new(Self {
            bundled,
            context: Mutex::new(None),
        })
    }

    pub(crate) fn context(&self) -> FontContext {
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
