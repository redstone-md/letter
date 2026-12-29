//! The words of a line.

/// Signs that join a number to the word before it: "Pulse=72".
const JOINTS: [char; 8] = ['=', ':', '|', '<', '>', '≤', '≥', '≈'];
/// A word of a line and where it starts.
pub(crate) type Word<'t> = (usize, &'t str);

pub(crate) fn words_of(line: &str) -> Vec<Word<'_>> {
    let mut at = 0;
    let words = line.split_whitespace().map(|word| {
        let start = at + line[at..].find(word).unwrap_or_default();
        at = start + word.len();
        (start, word)
    });
    words.collect()
}

/// The words of a line, and "Pulse=72" as two of them.
pub(super) fn apart(line: &str) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    for (mut start, mut word) in words_of(line) {
        // A link has numbers that say nothing.
        let is_link = word.contains("://") || word.contains(['@', '&', '?']);
        while let Some(end) = (!is_link).then(|| joint(word)).flatten() {
            words.push((start, &word[..end]));
            start += end;
            word = &word[end..];
        }
        words.push((start, word));
    }
    words
}

/// Where the number begins that a sign joins to other words.
fn joint(word: &str) -> Option<usize> {
    let mut before = ' ';
    for (at, sign) in word.char_indices() {
        let behind = &word[at + sign.len_utf8()..];
        let number = behind.trim_start_matches(['-', '−', '–']);
        let is_joint = JOINTS.contains(&sign) && (sign == '|' || !before.is_ascii_digit());
        if is_joint && number.starts_with(|sign: char| sign.is_ascii_digit()) {
            return Some(at + sign.len_utf8());
        }
        before = sign;
    }
    None
}
