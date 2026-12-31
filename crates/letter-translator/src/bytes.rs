//! The engine writes a letter that its vocabulary lacks as `<0x40>`, one for
//! each byte.

use std::ops::Range;

const LENGTH: usize = "<0x40>".len();

/// Reads such bytes as UTF-8, leaves out what is none, and moves the ranges.
pub fn repair(text: &str, ranges: &mut [Option<Range<usize>>]) -> String {
    let mut repaired = String::with_capacity(text.len());
    // Places of the text with those of the repaired one. A run is one place.
    let mut places = Vec::new();
    let mut run = Vec::new();
    let mut at = 0;
    while at < text.len() {
        if run.is_empty() {
            places.push((at, repaired.len()));
        }
        if let Some(byte) = byte(&text[at..]) {
            run.push(byte);
            at += LENGTH;
            continue;
        }
        if !run.is_empty() {
            close(&mut run, &mut repaired);
            places.push((at, repaired.len()));
        }
        let sign = text[at..].chars().next().unwrap_or(' ');
        repaired.push(sign);
        at += sign.len_utf8();
    }
    close(&mut run, &mut repaired);
    let place = |at: usize| {
        let next = places.partition_point(|(from, _)| *from < at);
        places.get(next).map_or(repaired.len(), |(_, to)| *to)
    };
    for range in ranges {
        let moved = range
            .take()
            .map(|range| place(range.start)..place(range.end));
        *range = moved.filter(|range| range.start < range.end);
    }
    repaired
}

fn byte(text: &str) -> Option<u8> {
    let digits = text.strip_prefix("<0x")?.get(..2)?;
    text[5..].starts_with('>').then_some(())?;
    u8::from_str_radix(digits, 16).ok()
}

fn close(run: &mut Vec<u8>, text: &mut String) {
    for piece in run.utf8_chunks() {
        text.push_str(piece.valid());
    }
    run.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_that_came_as_bytes_are_whole_again() {
        let mut ranges = [Some(3..15)];
        let text = repair("a b<0xC3><0xA9><0x40>c<0xFF>", &mut ranges);
        assert_eq!(text, "a bé@c");
        assert_eq!(ranges, [Some(3..6)]);
    }
}
