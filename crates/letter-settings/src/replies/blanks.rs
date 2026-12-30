use std::ops::Range;

/// Longer than this nobody asks; it is a text in braces then.
const MAX_QUESTION: usize = 300;

/// A place in a text that has to be filled before the letter goes out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blank {
    /// In bytes, with the braces.
    pub range: Range<usize>,
    pub kind: BlankKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlankKind {
    /// `{name}`: the recipient.
    Name,
    /// `{ask: which day?}`: the user answers the question.
    Ask(String),
}

/// The blanks of a text, first to last. Other text in braces is text. A letter
/// with one of them does not go out before the user has looked at it.
pub fn blanks_in(text: &str) -> Vec<Blank> {
    let mut blanks = Vec::new();
    let mut open = None;
    for (at, sign) in text.char_indices() {
        match sign {
            // The innermost brace counts.
            '{' => open = Some(at),
            '\n' => open = None,
            '}' => {
                if let Some(start) = open.take()
                    && let Some(kind) = kind_of(&text[start + 1..at])
                {
                    let range = start..at + 1;
                    blanks.push(Blank { range, kind });
                }
            }
            _ => {}
        }
    }
    blanks
}

/// The blank that Tab goes to from this place in the text, and the first one
/// again after the last.
pub fn next_blank(text: &str, after: usize) -> Option<Blank> {
    let mut blanks = blanks_in(text);
    let next = blanks.iter().position(|blank| blank.range.start >= after);
    (!blanks.is_empty()).then(|| blanks.swap_remove(next.unwrap_or_default()))
}

fn kind_of(inner: &str) -> Option<BlankKind> {
    if inner.len() > MAX_QUESTION {
        return None;
    }
    let inner = inner.trim();
    if inner.eq_ignore_ascii_case("name") {
        return Some(BlankKind::Name);
    }
    let (word, question) = inner.split_once(':')?;
    let question = question.trim();
    let is_ask = word.trim_end().eq_ignore_ascii_case("ask") && !question.is_empty();
    is_ask.then(|| BlankKind::Ask(question.to_owned()))
}
