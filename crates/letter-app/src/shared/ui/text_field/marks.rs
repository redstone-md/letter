//! Bold words and links in plain text: `**so**` and `[so](https://example.org)`.

use std::{ops::Range, sync::LazyLock};

use regex::Regex;

/// A part of a line that means more than its letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked<'t> {
    /// With its signs.
    pub range: Range<usize>,
    /// Without them.
    pub words: &'t str,
    pub mark: Mark<'t>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark<'t> {
    Bold,
    Link(&'t str),
}

static MARKS: LazyLock<Regex> = LazyLock::new(|| {
    let bold = r"\*\*(?<bold>[^\s*](?:[^*\n]*[^\s*])?)\*\*";
    let link = r#"\[(?<words>[^\[\]\n]+)\]\((?<address>(?i:https?://|mailto:)[^\s()<>"]+)\)"#;
    Regex::new(&format!("{bold}|{link}")).expect("the pattern is a constant")
});

/// The marked parts of a text in their order. Signs inside a word, as in
/// `2**3**4`, are what they look like.
pub fn marks(text: &str) -> impl Iterator<Item = Marked<'_>> {
    MARKS.captures_iter(text).filter_map(|found| {
        let whole = found.get(0)?;
        if let (Some(words), Some(address)) = (found.name("words"), found.name("address")) {
            return Some(Marked {
                range: whole.range(),
                words: words.as_str(),
                mark: Mark::Link(address.as_str()),
            });
        }
        let is_letter = |sign: Option<char>| sign.is_some_and(char::is_alphanumeric);
        let is_inside = is_letter(text[..whole.start()].chars().next_back())
            || is_letter(text[whole.end()..].chars().next());
        Some(Marked {
            range: whole.range(),
            words: found.name("bold").filter(|_| !is_inside)?.as_str(),
            mark: Mark::Bold,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_words_and_web_addresses_are_marked() {
        let found: Vec<_> =
            marks("**Yes**, see [the plan](https://a.example/p). 2**3**4").collect();
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].words, found[0].mark), ("Yes", Mark::Bold));
        assert_eq!(found[1].mark, Mark::Link("https://a.example/p"));
        assert_eq!(
            marks("[x](javascript:run) ** a ** [](https://a.example)").count(),
            0
        );
    }
}
