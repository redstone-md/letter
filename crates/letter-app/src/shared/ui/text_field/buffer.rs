use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// Text with a selection, addressed in UTF-8 bytes on grapheme boundaries. It
/// has no `Debug`, because it may be a password.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct EditBuffer {
    text: String,
    /// The end that stays in place while the selection grows.
    anchor: usize,
    cursor: usize,
}

impl EditBuffer {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    pub fn is_reversed(&self) -> bool {
        self.cursor < self.anchor
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn move_to(&mut self, offset: usize, extend: bool) {
        self.cursor = offset.min(self.text.len());
        if !extend {
            self.anchor = self.cursor;
        }
    }

    /// The end that stays in place, and the cursor.
    pub fn ends(&self) -> (usize, usize) {
        (self.anchor, self.cursor)
    }

    pub fn select(&mut self, anchor: usize, cursor: usize) {
        self.anchor = anchor.min(self.text.len());
        self.cursor = cursor.min(self.text.len());
    }

    /// Replaces the range and leaves the cursor after the new text.
    pub fn replace(&mut self, range: Range<usize>, new_text: &str) {
        self.text.replace_range(range.clone(), new_text);
        self.move_to(range.start + new_text.len(), false);
    }

    pub fn previous_grapheme(&self, offset: usize) -> usize {
        self.text[..offset]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    pub fn next_grapheme(&self, offset: usize) -> usize {
        self.text[offset..]
            .graphemes(true)
            .next()
            .map_or(offset, |grapheme| offset + grapheme.len())
    }

    pub fn previous_word(&self, offset: usize) -> usize {
        self.text[..offset]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    pub fn next_word(&self, offset: usize) -> usize {
        self.text[offset..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(index, word)| offset + index + word.len())
    }

    pub fn line_start(&self, offset: usize) -> usize {
        self.text[..offset].rfind('\n').map_or(0, |index| index + 1)
    }

    pub fn line_end(&self, offset: usize) -> usize {
        self.text[offset..]
            .find('\n')
            .map_or(self.text.len(), |index| offset + index)
    }

    /// Platform input methods count in UTF-16 units.
    pub fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let convert = |offset: usize| self.text[..offset].encode_utf16().count();
        convert(range.start)..convert(range.end)
    }

    pub fn range_of_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let convert = |target: usize| {
            let mut units = 0;
            self.text
                .char_indices()
                .find(|(_, character)| {
                    let reached = units >= target;
                    units += character.len_utf16();
                    reached
                })
                .map_or(self.text.len(), |(index, _)| index)
        };
        convert(range.start)..convert(range.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_whole_graphemes_and_converts_utf16_offsets() {
        let mut buffer = EditBuffer::default();
        buffer.replace(0..0, "Да👩‍🚀!");

        let family = buffer.previous_grapheme(buffer.text().len() - 1)..buffer.text().len() - 1;
        assert_eq!(&buffer.text()[family.clone()], "👩‍🚀");
        assert_eq!(buffer.to_utf16(&family), 2..7);
        assert_eq!(buffer.range_of_utf16(&(2..7)), family);

        buffer.replace(family, "");
        assert_eq!(buffer.text(), "Да!");
        assert_eq!(buffer.cursor(), "Да".len());
    }
}
