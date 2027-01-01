//! Finds the words in a text that lost letters.

use std::ops::Range;

use super::secrets;

/// Between two spaces.
pub struct Chunk<'a> {
    pub start: usize,
    pub text: &'a str,
}

/// A run of letters and signs, with at least one of each.
pub struct Damaged<'a> {
    pub range: Range<usize>,
    pub text: &'a str,
    /// The same with a sign after it that may be a letter or end a sentence.
    pub with_end: Option<&'a str>,
}

/// What a program writes for a letter that it does not have.
pub fn is_sign(sign: char) -> bool {
    matches!(sign, '?' | '\u{fffd}')
}

/// Addresses of pages and mail and words of a program, where a question mark
/// means itself.
fn is_address(chunk: &str) -> bool {
    let signs: Vec<char> = chunk.chars().collect();
    let is_program = signs.windows(3).any(|three| {
        three[0].is_alphanumeric() && ":;|<>{}()".contains(three[1]) && three[2].is_alphanumeric()
    });
    is_program || chunk.contains(['/', '=', '&', '@', '_', '#', '%', '\\'])
}

/// How many signs stand between two letters, outside of addresses. A line that
/// asks as people do in Spain has its question marks for that.
pub fn count_inside(line: &str) -> usize {
    if line.contains('¿') {
        return 0;
    }
    let words = chunks(line).filter(|chunk| !is_address(chunk.text));
    let signs = words.flat_map(|chunk| {
        let mut parts = chunk.text.split(is_sign).peekable();
        let mut is_after_letter = false;
        std::iter::from_fn(move || {
            let part = parts.next()?;
            if !part.is_empty() {
                is_after_letter = part.ends_with(char::is_alphabetic);
            }
            let next = parts.peek()?;
            Some(is_after_letter && next.starts_with(char::is_alphabetic))
        })
    });
    signs.filter(|is_inside| *is_inside).count()
}

/// Sums, codes and names of files: what must stay as it was sent.
fn is_exact(chunk: &str) -> bool {
    let mut parts = chunk.split('.').peekable();
    let mut has_dot_inside = false;
    while let Some(part) = parts.next() {
        let next = parts.peek().and_then(|next| next.chars().next());
        let last = part.chars().next_back();
        has_dot_inside |= last
            .zip(next)
            .is_some_and(|(last, next)| last.is_alphanumeric() && next.is_alphanumeric());
    }
    has_dot_inside || is_address(chunk) || chunk.contains(char::is_numeric)
}

pub fn chunks(text: &str) -> impl Iterator<Item = Chunk<'_>> {
    pieces(text, 0, |sign| !sign.is_whitespace())
}

pub fn damaged(text: &str) -> impl Iterator<Item = Damaged<'_>> {
    let chunks = chunks(text).filter(|it| it.text.contains(is_sign) && !is_exact(it.text));
    let chunks = chunks.filter(|it| !secrets::may_follow(&text[..it.start]));
    let runs = chunks.flat_map(|chunk| {
        pieces(chunk.text, chunk.start, |sign| {
            sign.is_alphabetic() || is_sign(sign)
        })
    });
    runs.filter_map(|run| {
        let word = without_end(run.text, &text[run.start + run.text.len()..]);
        let is_word = word.contains(is_sign) && word.contains(char::is_alphabetic);
        is_word.then(|| Damaged {
            range: run.start..run.start + word.len(),
            text: word,
            with_end: {
                let end = run.text[word.len()..].chars().next();
                end.map(|sign| &run.text[..word.len() + sign.len_utf8()])
            },
        })
    })
}

/// Without the signs at the end that may end the sentence.
fn without_end<'a>(run: &'a str, after: &str) -> &'a str {
    let word = run.trim_end_matches(is_sign);
    if word.len() == run.len() {
        return run;
    }
    let mut next = after.chars();
    let goes_on = match next.next() {
        Some(',') => true,
        Some(' ') => next
            .next()
            .is_some_and(|sign| sign.is_lowercase() || is_sign(sign)),
        _ => false,
    };
    let mut signs = run[word.len()..].chars();
    let one = signs.next().map_or(0, char::len_utf8);
    if goes_on {
        run
    } else if signs.next().is_some() {
        // Nobody ends a sentence twice, so the first one is a letter.
        &run[..word.len() + one]
    } else {
        word
    }
}

/// Runs of signs of one kind. `at` is the place of the text itself.
pub fn pieces(
    text: &str,
    at: usize,
    is_inside: fn(char) -> bool,
) -> impl Iterator<Item = Chunk<'_>> {
    let mut rest = 0;
    std::iter::from_fn(move || {
        let start = rest + text[rest..].find(is_inside)?;
        let end = text[start..].find(|sign| !is_inside(sign));
        let end = end.map_or(text.len(), |end| start + end);
        rest = end;
        Some(Chunk {
            start: at + start,
            text: &text[start..end],
        })
    })
}

/// How sure it is that a sentence begins at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beginning {
    Yes,
    Maybe,
    No,
}

pub fn beginning(text: &str, at: usize) -> Beginning {
    let before = text[..at].trim_end();
    let breaks = text[before.len()..at].matches('\n').count();
    let Some(last) = before.chars().next_back() else {
        return Beginning::Yes;
    };
    if breaks > 1 || (matches!(last, '.' | '!') && !is_short(before)) {
        Beginning::Yes
    } else if breaks > 0 || matches!(last, '.' | '!' | '?' | ':' | '„' | '"' | '\u{fffd}') {
        Beginning::Maybe
    } else {
        Beginning::No
    }
}

/// Whether a dot follows a number or a word as short as "č." and "tzv.".
fn is_short(before: &str) -> bool {
    let Some(before) = before.strip_suffix('.') else {
        return false;
    };
    let word = before.chars().rev().take_while(|it| it.is_alphanumeric());
    let is_number = before.ends_with(char::is_numeric);
    is_number || (1..=3).contains(&word.take(4).count())
}
