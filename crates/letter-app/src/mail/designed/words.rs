//! Other words in the place of those of the sender, for a translation.

use gpui::{Context, Task};
use letter_html::{NewWords, Passage};

use super::{DesignedLetter, LetterEvent};

/// What the page says in passages, once somebody asked for them.
#[derive(Default)]
pub(super) struct PageWords {
    passages: Option<Vec<Passage>>,
    put: Vec<NewWords>,
    asking: Option<Task<()>>,
}

impl DesignedLetter {
    /// The words of the sender. Empty until the page has answered, which
    /// `LetterEvent::Passages` tells.
    pub fn passages(&mut self, cx: &mut Context<Self>) -> &[Passage] {
        if self.words.passages.is_none()
            && self.words.asking.is_none()
            && let Some(page) = &self.page
        {
            let asked = page.passages();
            self.words.asking = Some(cx.spawn(async move |this, cx| {
                // Cancelled by a page that cannot be shown.
                let Ok(passages) = asked.await else { return };
                this.update(cx, |this, cx| {
                    this.words.passages = Some(passages);
                    cx.emit(LetterEvent::Passages);
                })
                .ok();
            }));
        }
        self.words.passages.as_deref().unwrap_or_default()
    }

    /// Shows other words in some passages, and those of the sender elsewhere.
    pub fn put(&mut self, words: Vec<NewWords>) {
        if words == self.words.put {
            return;
        }
        if let Some(page) = &self.page {
            if words.is_empty() {
                page.restore();
            } else {
                page.put(words.clone());
            }
            self.words.put = words;
        }
    }
}
