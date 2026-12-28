//! Quoted and forwarded messages inside a new one.

use crate::domain::draft::Original;

/// What stands around the two pieces of an original: its introduction and its
/// text. Mail programs fold and colour a quotation by these names.
pub(super) struct Frame {
    pub above: &'static str,
    pub between: &'static str,
    pub below: &'static str,
}

pub(super) fn frame(original: &Original) -> Frame {
    match original {
        Original::Quoted(_) => Frame {
            above: "<br><div class=\"gmail_quote\"><div>",
            between: "</div><blockquote type=\"cite\" style=\"margin:0 0 0 .8ex;\
                border-left:1px solid #ccc;padding-left:1ex\">",
            below: "</blockquote></div>",
        },
        Original::Forwarded(_) | Original::Attached(_) => Frame {
            above: "<br><div class=\"moz-forward-container\"><div>",
            between: "</div><br><div>",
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
