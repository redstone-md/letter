/// Signs that nobody sees. Some turn the text around them, which lets `exe.pdf`
/// be a program; others break a word in two for a rule that reads it, or make
/// two names look like one.
///
/// Two of them join or part the letters around them, see [`shapes_letters`].
pub fn is_invisible(sign: char) -> bool {
    matches!(sign,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
        | '\u{e0000}'..='\u{e007f}')
}

/// Whether an invisible sign changes how its neighbours look, as in Persian
/// words and in emoji of several parts. A text that is shown keeps it.
pub fn shapes_letters(sign: char) -> bool {
    matches!(sign, '\u{200c}' | '\u{200d}')
}
