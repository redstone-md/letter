//! What is being fetched from a server, and for what.

use std::collections::HashMap;

use letter_mail::MessageId;

/// What the user waits for. The server always sends the whole mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// The rest of a mail, or all its files.
    Whole,
    /// One of its files, by its place.
    File(usize),
    /// The mail as it came, for a place outside of Letter.
    Original,
}

#[derive(Debug, Default)]
pub struct Downloads(HashMap<(MessageId, Part), usize>);

impl Downloads {
    pub fn has(&self, mail: MessageId, part: Part) -> bool {
        self.0.contains_key(&(mail, part))
    }

    /// Whether anything is fetched that will stand in the mail itself.
    pub fn is_for(&self, mail: MessageId) -> bool {
        let mut parts = self.0.keys();
        parts.any(|(of, part)| *of == mail && *part != Part::Original)
    }

    pub fn has_original(&self) -> bool {
        self.0.keys().any(|(_, part)| *part == Part::Original)
    }

    pub(super) fn begin(&mut self, mail: MessageId, part: Part) {
        *self.0.entry((mail, part)).or_default() += 1;
    }

    pub(super) fn end(&mut self, mail: MessageId, part: Part) {
        let Some(count) = self.0.get_mut(&(mail, part)) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            self.0.remove(&(mail, part));
        }
    }
}

#[cfg(test)]
impl crate::session::Session {
    /// As if the server took its time.
    pub(crate) fn hold_file(
        &mut self,
        (mail, part): (MessageId, Part),
        is_held: bool,
        cx: &mut gpui::Context<Self>,
    ) {
        let downloads = &mut self.mail.downloading;
        if is_held {
            downloads.begin(mail, part);
        } else {
            downloads.end(mail, part);
        }
        cx.notify();
    }
}
