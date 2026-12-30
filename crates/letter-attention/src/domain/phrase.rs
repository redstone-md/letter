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
    let start = match ends(text, 0..found.start).last() {
        Some(end) if found.start - end <= REACH => end,
        None if found.start <= REACH => 0,
        _ => found.start,
    };
    // An end is behind its sign, which the quote leaves out.
    let stop = ends(text, found.end..text.len()).next();
    let end = match stop.map(|end| end - 1) {
        Some(stop) if stop - found.end <= REACH => stop,
        None if text.len() - found.end <= REACH => text.len(),
        _ => found.end,
    };
    // The finding itself may begin with the last words of another phrase.
    let first = ends(text, found.clone()).next().filter(|end| {
        let (head, rest) = words.split_at(end - found.start);
        head.split_whitespace().count() <= REMNANT && rest.split_whitespace().count() > REMNANT
    });
    let start = first.unwrap_or(start);
    let phrase = text.get(start..end)?;
    let start = end - phrase.trim_start().len();
    Some(start..start + phrase.trim().len())
}

/// Where phrases end in a part of the text, behind the sign. All these signs are
/// one byte long.
fn ends(text: &str, part: Range<usize>) -> impl Iterator<Item = usize> {
    let signs = text[part.clone()].char_indices();
    let signs = signs.map(move |(at, sign)| (part.start + at, sign));
    signs
        .filter(|(at, sign)| is_end(text, *at, *sign))
        .map(|(at, _)| at + 1)
}

/// A dot inside "example.com" or a comma in "1,000" ends nothing, nor does the
/// dot of "30. prosince" and "30. 12. 2026".
fn is_end(text: &str, at: usize, sign: char) -> bool {
    let is_sign = matches!(sign, '\n' | ',' | '.' | ';' | ':' | '!' | '?');
    if !is_sign {
        return false;
    }
    let behind = &text[at + 1..];
    let is_open = sign == '.' && text[..at].ends_with(|sign: char| sign.is_ascii_digit());
    let goes_on = |sign: char| sign.is_lowercase() || sign.is_ascii_digit();
    let is_date = is_open && behind.trim_start_matches(' ').starts_with(goes_on);
    !is_date && behind.chars().next().is_none_or(char::is_whitespace)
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
    fn a_date_with_dots_is_not_cut() {
        let text = "Dobrý den. Vaše doména končí 30. prosince 2026. Děkujeme.";
        let start = text.find("končí 30").expect("in the text");
        let phrase = around(text, start..start + "končí 30".len()).expect("a phrase");
        assert_eq!(&text[phrase], "Vaše doména končí 30. prosince 2026");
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
