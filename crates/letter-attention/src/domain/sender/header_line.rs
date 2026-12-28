/// Longer lines are not written by honest servers.
const LONGEST_LINE: usize = 16 * 1024;

/// A structured header value, cut at its semicolons.
///
/// A sender chooses the envelope address and the signing domain that servers
/// copy into these lines. So quotes and comments are followed exactly, and a
/// line that could be read in two ways is not read at all.
#[derive(Debug, Default)]
pub(super) struct HeaderLine {
    /// Without comments; blanks inside quotes became `_`, and there are none
    /// around `=`.
    pub parts: Vec<String>,
    /// The text of the outermost comments.
    pub comments: Vec<String>,
}

impl HeaderLine {
    pub fn read(line: &str) -> Option<Self> {
        if line.len() > LONGEST_LINE {
            return None;
        }
        let mut read = Self::default();
        let (mut part, mut comment) = (String::new(), String::new());
        let (mut depth, mut is_quoted, mut is_value_next) = (0_u32, false, false);
        let mut letters = line.chars();
        while let Some(letter) = letters.next() {
            if depth > 0 {
                match letter {
                    // An address in quotes may hold brackets that end the
                    // comment too early.
                    '"' | '\\' => return None,
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    read.comments.push(std::mem::take(&mut comment));
                    if !is_value_next {
                        part.push(' ');
                    }
                } else {
                    comment.push(letter);
                }
            } else if is_quoted {
                match letter {
                    '"' => is_quoted = false,
                    '\\' => part.push(plain(letters.next()?)),
                    _ => part.push(plain(letter)),
                }
            } else {
                match letter {
                    '(' => depth = 1,
                    ';' => {
                        read.parts.push(std::mem::take(&mut part));
                        is_value_next = false;
                    }
                    // Not the first one in a word: a value such as `AbCd==`.
                    '=' if !is_value_next && has_value(&part) => part.push('='),
                    '=' => {
                        part.truncate(part.trim_end().len());
                        part.push('=');
                        is_value_next = true;
                    }
                    _ if letter.is_whitespace() => {
                        if !is_value_next {
                            part.push(' ');
                        }
                    }
                    _ => {
                        is_quoted = letter == '"';
                        is_value_next = false;
                        if !is_quoted {
                            part.push(letter);
                        }
                    }
                }
            }
        }
        if depth > 0 || is_quoted {
            return None;
        }
        read.parts.push(part);
        Some(read)
    }
}

/// Whether the last word already stands behind its `=`.
fn has_value(part: &str) -> bool {
    part.rsplit(char::is_whitespace)
        .next()
        .is_some_and(|word| word.contains('='))
}

fn plain(letter: char) -> char {
    if letter.is_whitespace() || letter == '=' {
        '_'
    } else {
        letter
    }
}
