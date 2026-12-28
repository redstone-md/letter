//! Quoted and forwarded messages inside a new one.

use crate::domain::draft::Original;

/// What stands around the two pieces of an original: its introduction and its
/// text. Mail programs fold and colour a quotation by these names, and the
/// class is `look::SCOPE`.
pub(super) struct Frame {
    pub above: &'static str,
    pub between: &'static str,
    pub below: &'static str,
}

pub(super) fn frame(original: &Original) -> Frame {
    match original {
        Original::Quoted(_) => Frame {
            above: "<br><div class=\"gmail_quote\"><div>",
            between: "</div><blockquote type=\"cite\" class=\"letter-original\" style=\"margin:0 0 0 .8ex;\
                border-left:1px solid #ccc;padding-left:1ex\">",
            below: "</blockquote></div>",
        },
        Original::Forwarded(_) | Original::Attached(_) => Frame {
            above: "<br><div class=\"moz-forward-container\"><div>",
            between: "</div><br><div class=\"letter-original\">",
            below: "</div></div>",
        },
    }
}

/// The original as text. An attached one is a file and stands nowhere in it.
pub(super) fn plain(original: &Original) -> Option<String> {
    match original {
        Original::Quoted(text) => Some(joined(&text.intro, "\n", &quoted(&text.text))),
        Original::Forwarded(text) => Some(joined(&text.intro, "\n\n", text.text.trim_end())),
        Original::Attached(_) => None,
    }
}

fn joined(intro: &str, gap: &str, text: &str) -> String {
    let intro = intro.trim_end();
    if intro.is_empty() || text.is_empty() {
        return format!("{intro}{text}");
    }
    format!("{intro}{gap}{text}")
}

fn quoted(text: &str) -> String {
    let lines: Vec<String> = text
        .trim_end()
        .lines()
        .map(|line| match line {
            "" => ">".to_owned(),
            // Quotes of quotes read ">>" and not "> >".
            line if line.starts_with('>') => format!(">{line}"),
            line => format!("> {line}"),
        })
        .collect();
    lines.join("\n")
}

/// The source of a message without its `Bcc` header, which only the
/// user's own copy of a sent message has. Every other byte stays.
pub(crate) fn without_blind_copies(source: &[u8]) -> Vec<u8> {
    let mut kept = Vec::with_capacity(source.len());
    let mut rest = source;
    let mut is_inside = false;
    let mut is_blind = false;
    while !rest.is_empty() {
        let end = rest.iter().position(|byte| *byte == b'\n');
        let (line, after) = rest.split_at(end.map_or(rest.len(), |at| at + 1));
        let is_empty = line.trim_ascii().is_empty();
        // A folded header goes on in lines that begin with a space.
        let goes_on = line.starts_with(b" ") || line.starts_with(b"\t");
        if is_empty && is_inside && !goes_on {
            break;
        }
        is_inside |= !is_empty;
        if !goes_on {
            is_blind = is_blind_copy(line);
        }
        if !is_blind {
            kept.extend_from_slice(line);
        }
        rest = after;
    }
    kept.extend_from_slice(rest);
    kept
}

fn is_blind_copy(line: &[u8]) -> bool {
    let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
    let name = name.trim_ascii_end();
    name.eq_ignore_ascii_case(b"Bcc") || name.eq_ignore_ascii_case(b"Resent-Bcc")
}
