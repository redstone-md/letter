use letter_core::{is_invisible, shapes_letters};

/// What a stored text is better without.
pub(super) fn is_dropped(sign: char) -> bool {
    (is_invisible(sign) && !shapes_letters(sign)) || (sign.is_control() && !sign.is_whitespace())
}

/// One line with single spaces and without invisible signs.
pub(super) fn one_line(text: &str) -> String {
    let visible: String = text.chars().filter(|sign| !is_dropped(*sign)).collect();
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
        result.extend(line.chars().filter(|sign| !is_dropped(*sign)));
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
