//! Cuts quotes where a phrase begins and ends. The findings mark only the
//! words that decided, which alone read like torn paper.

use std::ops::Range;

/// A phrase does not reach further than this beyond the finding, in bytes.
const REACH: usize = 70;
/// So many words before a comma belong to the sentence before it.
const REMNANT: usize = 2;

/// The phrase around `found`. Without a clean end nearby the finding stays as
/// it is on that side.
pub(crate) fn around(text: &str, found: Range<usize>) -> Option<Range<usize>> {
    let words = text.get(found.clone())?;
    let before = &text[..found.start];
    let after = &text[found.end..];
    let start = match ends(before).last() {
        Some(end) if found.start - end <= REACH => end,
        None if found.start <= REACH => 0,
        _ => found.start,
    };
    let end = match stop(after) {
        Some(stop) if stop <= REACH => found.end + stop,
        None if after.len() <= REACH => text.len(),
        _ => found.end,
    };
    // The finding itself may begin with the last words of another phrase.
    let first = ends(words).next().filter(|end| {
        let head = &words[..*end];
        let rest = &words[*end..];
        head.split_whitespace().count() <= REMNANT && rest.split_whitespace().count() > REMNANT
    });
    let start = first.map_or(start, |end| found.start + end);
    let phrase = text.get(start..end)?;
    let start = end - phrase.trim_start().len();
    Some(start..start + phrase.trim().len())
}

/// Where a phrase ended, after its sign.
fn ends(text: &str) -> impl Iterator<Item = usize> {
    let mut signs = text.char_indices().peekable();
    std::iter::from_fn(move || {
        while let Some((at, sign)) = signs.next() {
            let next = signs.peek().map(|(_, next)| *next);
            if is_end(sign, next) {
                return Some(at + sign.len_utf8());
            }
        }
        None
    })
}

fn stop(text: &str) -> Option<usize> {
    let mut signs = text.char_indices().peekable();
    while let Some((at, sign)) = signs.next() {
        if is_end(sign, signs.peek().map(|(_, next)| *next)) {
            return Some(at);
        }
    }
    None
}

/// A dot inside "example.com" or a comma in "1,000" ends nothing.
fn is_end(sign: char, next: Option<char>) -> bool {
    match sign {
        '\n' => next.is_none_or(|next| next.is_whitespace()),
        ',' | '.' | ';' | ':' | '!' | '?' => next.is_none_or(char::is_whitespace),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::around;

    #[test]
    fn a_quote_begins_and_ends_with_its_phrase() {
        let text = "Please check the owner data, the domain host.example will be locked \
                    on Friday. Thank you.";
        let of = |words: &str| {
            let start = text.find(words).expect("in the text");
            around(text, start..start + words.len()).map(|phrase| &text[phrase])
        };
        let whole = Some("the domain host.example will be locked on Friday");
        assert_eq!(of("will be locked"), whole);
        assert_eq!(of("domain host.example will be"), whole);
        // Its first word belongs to the phrase before.
        assert_eq!(of("data, the domain host.example will be locked"), whole);
    }

    #[test]
    fn a_text_without_an_end_keeps_the_finding() {
        let text = format!("{} will be locked {}", "я".repeat(200), "ж ".repeat(200));
        let start = text.find("will").expect("in the text");
        let quote = around(&text, start..start + 14);
        assert_eq!(quote, Some(start..start + 14));
        assert_eq!(around("ab", 1..9), None);
    }
}
