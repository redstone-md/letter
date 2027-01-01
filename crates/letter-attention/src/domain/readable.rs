//! Words of a mail as a reader sees them.

use std::{borrow::Cow, sync::LazyLock};

use regex::Regex;

use super::mask::one_line;

/// Marks of a page that programs also write into plain text. Other words in
/// angle brackets stay: "write to <name>".
static MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)<!--.{0,500}?-->|</?(?:a|b|blockquote|br|code|details|div|em|font|h[1-6]|hr|i|img",
        r"|kbd|li|ol|p|pre|small|span|strong|sub|summary|sup|table|tbody|td|th|thead|tr|u|ul)",
        r"(?:\s[^<>]{0,500})?\s?/?>",
    ))
    .expect("constant pattern")
});

/// One line without markup: `B&apos;s <code>cart</code>` is "B's cart".
#[must_use]
pub fn readable(text: &str) -> String {
    let words = one_line(text);
    if !words.contains(['&', '<']) {
        return words;
    }
    let decoded = html_escape::decode_html_entities(&words);
    match MARKUP.replace_all(&decoded, " ") {
        Cow::Borrowed(plain) => plain.to_owned(),
        // "<code>cart</code>, which" has no space before its comma.
        Cow::Owned(plain) => one_line(&plain).replace(" ,", ",").replace(" .", "."),
    }
}

#[cfg(test)]
mod tests {
    use super::readable;

    #[test]
    fn markup_goes_and_words_in_brackets_stay() {
        for (raw, words) in [
            ("B&apos;s <code>cart</code>, &amp; more", "B's cart, & more"),
            ("one<br/>two\n  three", "one two three"),
            ("&lt;b&gt;closed&lt;/b&gt;", "closed"),
            (
                "write to <mira@shop.example>",
                "write to <mira@shop.example>",
            ),
            (
                "a < b && c > d &nosuch; &#0; &#x110000;",
                "a < b && c > d &nosuch; &#0; &#x110000;",
            ),
        ] {
            assert_eq!(readable(raw), words);
        }
    }
}
