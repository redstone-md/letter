//! Lists and quotes in plain text: every line says by its first signs what it
//! is.

use std::ops::Range;

/// What a line can be turned into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStyle {
    Bullets,
    Numbers,
    Quote,
}

/// What a line is by its first signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Words,
    Bullet,
    Number,
    Quote,
}

/// The kind of a line and its words without the signs. A list inside a quote
/// counts as quote.
pub fn kind_of(line: &str) -> (LineKind, &str) {
    let signs = Signs::of(line);
    if signs.quote > 0 {
        return (LineKind::Quote, &line[signs.quote..]);
    }
    let kind = match signs.list {
        // "28. December" is no list.
        Some(Item {
            number: Some(number),
            ..
        }) if number > 20 => LineKind::Words,
        Some(Item {
            number: Some(_), ..
        }) => LineKind::Number,
        Some(Item { number: None, .. }) => LineKind::Bullet,
        None => LineKind::Words,
    };
    let start = if kind == LineKind::Words {
        0
    } else {
        signs.len()
    };
    (kind, &line[start..])
}

/// A change of the text and where the cursor stands after it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub range: Range<usize>,
    pub text: String,
    pub cursor: usize,
}

/// The signs before the words of a line, in bytes.
#[derive(Default, Clone, Copy)]
struct Signs {
    /// `> > `
    quote: usize,
    /// Spaces before the sign of the list.
    indent: usize,
    list: Option<Item>,
}

#[derive(Clone, Copy)]
struct Item {
    /// With the space behind it.
    len: usize,
    /// `None` for a bullet.
    number: Option<u32>,
}

impl Signs {
    fn of(line: &str) -> Self {
        let mut quote = 0;
        while line[quote..].starts_with('>') {
            quote += 1;
            quote += usize::from(line[quote..].starts_with(' '));
        }
        let rest = &line[quote..];
        let words = rest.trim_start_matches(' ');
        Self {
            quote,
            indent: rest.len() - words.len(),
            list: Item::of(words),
        }
    }

    fn len(self) -> usize {
        self.quote + self.list.map_or(0, |item| self.indent + item.len)
    }
}

impl Item {
    fn of(words: &str) -> Option<Self> {
        if ["- ", "* ", "• "]
            .iter()
            .any(|sign| words.starts_with(sign))
        {
            let len = words.find(' ')? + 1;
            return Some(Self { len, number: None });
        }
        let digits = words.bytes().take_while(u8::is_ascii_digit).count();
        let is_item = [". ", ") "]
            .iter()
            .any(|sign| words[digits..].starts_with(sign));
        let number = words[..digits].parse().ok()?;
        (is_item && digits <= 3).then_some(Self {
            len: digits + 2,
            number: Some(number),
        })
    }
}

/// What Enter does in a list or a quote: the next line begins like this one, and
/// a line without words ends it. `None` elsewhere.
pub(super) fn break_line(text: &str, cursor: usize) -> Option<Change> {
    let line = line_around(text, cursor);
    let words = &text[line.clone()];
    let signs = Signs::of(words);
    if signs.len() == 0 || cursor < line.start + signs.len() {
        return None;
    }
    if words[signs.len()..].trim().is_empty() {
        // Of a list in a quote only the list ends.
        let kept = if signs.list.is_some() { signs.quote } else { 0 };
        return Some(Change {
            range: line.start + kept..line.end,
            text: String::new(),
            cursor: line.start + kept,
        });
    }
    let number = signs.list.and_then(|item| item.number);
    // "28. December" is no list.
    if number.is_some_and(|number| !follows(text, line.start, number)) {
        return None;
    }
    let mut inserted = format!("\n{}", &words[..signs.len()]);
    if let Some(number) = number {
        inserted = format!("\n{}", with_number(&words[..signs.len()], number + 1));
    }
    let end = cursor + inserted.len();
    let (rest, renumbered) = match number {
        Some(number) => renumber(text, line.end, number + 2),
        None => (line.end..line.end, String::new()),
    };
    inserted.push_str(&text[cursor..line.end]);
    inserted.push_str(&renumbered);
    Some(Change {
        range: cursor..rest.end,
        text: inserted,
        cursor: end,
    })
}

/// Backspace right behind the sign of a line takes away the whole sign.
pub(super) fn erase_sign(text: &str, cursor: usize) -> Option<Range<usize>> {
    let line = line_around(text, cursor);
    let signs = Signs::of(&text[line.clone()]);
    let is_behind = signs.len() > 0 && cursor == line.start + signs.len();
    let item = signs.list.map_or(signs.quote, |item| item.len);
    is_behind.then(|| cursor - item..cursor)
}

/// Turns the lines of a selection into a list or a quote, or back.
pub(super) fn restyle(text: &str, selection: Range<usize>, style: LineStyle) -> Change {
    let end = line_around(text, selection.end).end;
    let range = line_around(text, selection.start).start..end;
    let block = &text[range.clone()];
    let is_alone = !block.contains('\n');
    let is_styled = are_styled(block, style);
    let mut number = 0;
    let lines = block.split('\n').map(|line| {
        let signs = Signs::of(line);
        let words = &line[signs.len()..];
        let quote = &line[..signs.quote];
        if style == LineStyle::Quote {
            return if is_styled {
                let own = line.strip_prefix('>').unwrap_or(line);
                own.strip_prefix(' ').unwrap_or(own).to_owned()
            } else {
                format!("> {line}")
            };
        }
        if !is_alone && line.trim().is_empty() {
            return line.to_owned();
        }
        if is_styled {
            return format!("{quote}{words}");
        }
        let indent = " ".repeat(signs.list.map_or(0, |_| signs.indent));
        number += 1;
        match style {
            LineStyle::Numbers => format!("{quote}{indent}{number}. {words}"),
            _ => format!("{quote}{indent}- {words}"),
        }
    });
    let restyled = lines.collect::<Vec<_>>().join("\n");
    // The cursor keeps its place among the words.
    let behind = (end - selection.end).min(restyled.len());
    let mut cursor = restyled.len() - behind;
    while !restyled.is_char_boundary(cursor) {
        cursor -= 1;
    }
    Change {
        cursor: range.start + cursor,
        range,
        text: restyled,
    }
}

/// Whether every line that the selection touches is of this kind.
pub(super) fn is_styled(text: &str, selection: Range<usize>, style: LineStyle) -> bool {
    let end = line_around(text, selection.end).end;
    are_styled(&text[line_around(text, selection.start).start..end], style)
}

fn are_styled(block: &str, style: LineStyle) -> bool {
    let is_alone = !block.contains('\n');
    let mut lines = block
        .split('\n')
        .filter(|line| is_alone || !line.trim().is_empty())
        .peekable();
    lines.peek().is_some() && lines.all(|line| has_style(line, style))
}

fn has_style(line: &str, style: LineStyle) -> bool {
    let signs = Signs::of(line);
    match style {
        LineStyle::Quote => signs.quote > 0,
        LineStyle::Bullets => signs.list.is_some_and(|item| item.number.is_none()),
        LineStyle::Numbers => signs.list.is_some_and(|item| item.number.is_some()),
    }
}

/// Without its line break.
fn line_around(text: &str, offset: usize) -> Range<usize> {
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let end = text[offset..].find('\n');
    start..end.map_or(text.len(), |index| offset + index)
}

/// Whether the number begins a list, or goes on after the line above.
fn follows(text: &str, start: usize, number: u32) -> bool {
    let above = start
        .checked_sub(1)
        .map(|end| &text[line_around(text, end)])
        .and_then(|line| Signs::of(line).list?.number);
    number == 1 || above.is_some_and(|above| above.checked_add(1) == Some(number))
}

fn with_number(signs: &str, number: u32) -> String {
    let digits = signs.find(|sign: char| sign.is_ascii_digit());
    let start = digits.unwrap_or(signs.len());
    let end = signs.trim_end_matches([' ', '.', ')']).len().max(start);
    format!("{}{number}{}", &signs[..start], &signs[end..])
}

/// The items after `start`, the end of a line, counted from `number` on.
fn renumber(text: &str, start: usize, mut number: u32) -> (Range<usize>, String) {
    let (mut end, mut written) = (start, String::new());
    while end < text.len() {
        let line = line_around(text, end + 1);
        let words = &text[line.clone()];
        let signs = Signs::of(words);
        let known = signs.list.and_then(|item| item.number);
        if known.is_none_or(|known| known + 1 != number) {
            break;
        }
        written.push('\n');
        written.push_str(&with_number(&words[..signs.len()], number));
        written.push_str(&words[signs.len()..]);
        number += 1;
        end = line.end;
    }
    (start..end, written)
}

#[cfg(test)]
mod tests;
