//! What a password field gives away: how many signs it holds, and nothing else.

use std::ops::Range;

use gpui::SharedString;

use super::field::TextField;

const DOT: char = '•';

impl TextField {
    /// What is drawn: the text, or one dot per character when masked.
    pub(super) fn displayed(&self) -> SharedString {
        if self.masked {
            DOT.to_string()
                .repeat(self.buffer.text().chars().count())
                .into()
        } else {
            self.buffer.text().to_owned().into()
        }
    }

    pub(super) fn to_displayed(&self, offset: usize) -> usize {
        if self.masked {
            self.buffer.text()[..offset].chars().count() * DOT.len_utf8()
        } else {
            offset
        }
    }

    pub(super) fn offset_of_displayed(&self, offset: usize) -> usize {
        if self.masked {
            let index = offset / DOT.len_utf8();
            let text = self.buffer.text();
            text.char_indices()
                .nth(index)
                .map_or(text.len(), |(index, _)| index)
        } else {
            offset
        }
    }

    /// A cursor that stops at words would show where they begin.
    pub(super) fn word_before(&self, offset: usize) -> usize {
        if self.masked {
            0
        } else {
            self.buffer.previous_word(offset)
        }
    }

    pub(super) fn word_after(&self, offset: usize) -> usize {
        if self.masked {
            self.buffer.text().len()
        } else {
            self.buffer.next_word(offset)
        }
    }

    /// What input methods and dictation may read of the text around the cursor.
    /// They count in UTF-16 units, so the dots do as well.
    pub(super) fn readable(&self, range: Range<usize>) -> String {
        let text = &self.buffer.text()[range];
        if self.masked {
            DOT.to_string().repeat(text.encode_utf16().count())
        } else {
            text.to_owned()
        }
    }
}
