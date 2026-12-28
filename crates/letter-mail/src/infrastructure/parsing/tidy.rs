/// These reverse the text after them, which lets `exe.pdf` be a program.
const DIRECTION_MARKS: &[char] = &[
    '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}',
    '\u{2067}', '\u{2068}', '\u{2069}',
];

/// Nobody sees them, but they break a word in two for a rule that reads it.
const INVISIBLE: &[char] = &[
    '\u{ad}', '\u{34f}', '\u{200b}', '\u{2060}', '\u{2061}', '\u{2062}', '\u{2063}', '\u{2064}',
    '\u{feff}',
];

pub(super) fn is_invisible(sign: char) -> bool {
    INVISIBLE.contains(&sign)
        || DIRECTION_MARKS.contains(&sign)
        || (sign.is_control() && !sign.is_whitespace())
}

/// One line with single spaces and without invisible signs.
pub(super) fn one_line(text: &str) -> String {
    let visible: String = text.chars().filter(|sign| !is_invisible(*sign)).collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text as it is stored: without invisible signs, trailing spaces and runs of
/// blank lines.
pub(super) fn tidy(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut blank_lines = 0;
    for line in text.lines().map(str::trim_end) {
        let before = result.len();
        if before > 0 {
            result.push('\n');
        }
        let content = result.len();
        result.extend(line.chars().filter(|sign| !is_invisible(*sign)));
        if !result[content..].trim().is_empty() {
            blank_lines = 0;
            continue;
        }
        blank_lines += 1;
        result.truncate(if blank_lines > 1 { before } else { content });
    }
    result.truncate(result.trim_end().len());
    result
}
