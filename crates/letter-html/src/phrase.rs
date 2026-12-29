//! Finds the same words in two forms of one text.

use std::ops::Range;

use letter_core::is_invisible;

/// Words of a text, kept in a form in which they are found again in another
/// rendering of it: letter case, line breaks and invisible characters differ
/// between what the rules read and what a page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase {
    words: String,
    /// How often the same words stand before these.
    before: usize,
}

impl Phrase {
    /// `None` for a range that does not fit the text or holds no words.
    pub fn cut(text: &str, range: Range<usize>) -> Option<Self> {
        let words = Folded::new(text.get(range.clone())?).text;
        let words = words.trim().to_owned();
        if words.is_empty() {
            return None;
        }
        let earlier = Folded::new(text.get(..range.start)?).text;
        let before = earlier.matches(&words).count();
        Some(Self { words, before })
    }

    /// Where the words stand. The same place is meant when they occur several
    /// times; `None` when it does not exist here.
    pub fn find(&self, text: &str) -> Option<Range<usize>> {
        let folded = Folded::new(text);
        let mut found = folded.text.match_indices(&self.words);
        let first = found.next();
        let (start, _) = match self.before {
            0 => first?,
            later => match found.nth(later - 1) {
                Some(same) => same,
                // Words that stand only once cannot be confused.
                None if folded.text.matches(&self.words).count() == 1 => first?,
                None => return None,
            },
        };
        folded.source(start..start + self.words.len())
    }
}

/// Every place where words stand that somebody typed, in the order of the text.
pub(crate) fn everywhere(words: &str, text: &str) -> Vec<Range<usize>> {
    let words = Folded::new(words).text;
    let words = words.trim();
    if words.is_empty() {
        return Vec::new();
    }
    let folded = Folded::new(text);
    let found = folded.text.match_indices(words);
    found
        .filter_map(|(start, words)| folded.source(start..start + words.len()))
        .collect()
}

/// Bytes that `in_order` looks through at most. Thousands of links that a long
/// text does not have would hold up the window.
const MOST_LOOKED_AT: usize = 64 * 1024 * 1024;

/// Where each of the words stands, one after the other, in a text that says the
/// same in another way. Words that are not there are passed over, and so are all
/// once the text was looked through too often. With `true`
/// the next words may stand within these.
pub(crate) fn in_order<'a>(
    words: impl Iterator<Item = (&'a str, bool)>,
    text: &str,
) -> Vec<Option<Range<usize>>> {
    let folded = Folded::new(text);
    let (mut from, mut looked_at) = (0, 0);
    words
        .map(|(words, may_hold_next)| {
            let words = Folded::new(words).text;
            let words = words.trim();
            if words.is_empty() || looked_at > MOST_LOOKED_AT {
                return None;
            }
            let found = folded.text[from..].match_indices(words);
            let mut found = found.map(|(start, _)| from + start..from + start + words.len());
            let place = found.find(|place| folded.is_whole(place));
            let end = place.as_ref().map_or(folded.text.len(), |place| place.end);
            looked_at += end - from;
            let place = place?;
            from = if may_hold_next {
                place.start
            } else {
                place.end
            };
            folded.source(place)
        })
        .collect()
}

/// A text in lower case with single spaces, and the way back from it.
struct Folded {
    text: String,
    /// Start in `text` and the bytes of the source, for each kept character.
    places: Vec<(usize, Range<usize>)>,
}

impl Folded {
    fn new(source: &str) -> Self {
        let mut folded = Self {
            text: String::with_capacity(source.len()),
            places: Vec::with_capacity(source.len()),
        };
        for (start, letter) in source.char_indices() {
            if is_invisible(letter) {
                continue;
            }
            let end = start + letter.len_utf8();
            // The sign stands for a picture inside the line.
            if letter.is_whitespace() || letter == '\u{fffc}' {
                if !folded.text.ends_with(' ') {
                    folded.places.push((folded.text.len(), start..end));
                    folded.text.push(' ');
                }
                continue;
            }
            folded.places.push((folded.text.len(), start..end));
            folded.text.extend(letter.to_lowercase());
        }
        folded
    }

    /// Whether no word goes on before or after the place.
    fn is_whole(&self, place: &Range<usize>) -> bool {
        let before = self.text[..place.start].chars().next_back();
        let after = self.text[place.end..].chars().next();
        let goes_on = |letter: Option<char>| letter.is_some_and(char::is_alphanumeric);
        !goes_on(before) && !goes_on(after)
    }

    fn source(&self, range: Range<usize>) -> Option<Range<usize>> {
        let at = |place: usize| self.places.partition_point(|(start, _)| *start <= place);
        let first = self.places.get(at(range.start).checked_sub(1)?)?;
        let last = self
            .places
            .get(at(range.end.checked_sub(1)?).checked_sub(1)?)?;
        Some(first.1.start..last.1.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_in_another_rendering_at_the_same_place() {
        let read = "Reply within 24 hours.\nOtherwise, within 24 hours, the IP is locked.";
        let start = read.rfind("within").expect("the second one");
        let phrase = Phrase::cut(read, start..start + "within 24 hours".len());
        let phrase = phrase.expect("words");

        let shown = "REPLY WITHIN\u{a0}24 HOURS. Otherwise, with\u{ad}in  24\nhours, the IP";
        let place = phrase.find(shown).expect("a place");

        assert_eq!(&shown[place], "with\u{ad}in  24\nhours");
        assert_eq!(phrase.find("nothing of it"), None);
        assert_eq!(Phrase::cut("Да", 1..2), None);
    }
}
