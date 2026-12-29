//! What the user formatted, as other mail programs show it. The draft keeps the
//! text with its signs, so an opened draft looks as it was left.

use std::fmt::Write;

use letter_mail::{Draft, HtmlBody};

use crate::shared::ui::{LineKind, Mark, kind_of, marks};

/// Gives a letter that goes out its two versions: words without signs, and a
/// simple page. A text without formatting stays the text it is.
pub fn format(draft: &mut Draft) {
    let body = &draft.body;
    let has_marks = marks(body).next().is_some();
    let has_blocks = body.lines().any(|line| kind_of(line).0 != LineKind::Words);
    if draft.html.is_some() || !has_marks && !has_blocks {
        return;
    }
    let markup = page(body);
    draft.body = body.split('\n').map(plain).collect::<Vec<_>>().join("\n");
    draft.html = Some(HtmlBody {
        markup,
        images: Vec::new(),
    });
}

/// A link names its address behind its words.
fn plain(line: &str) -> String {
    let mut words = String::with_capacity(line.len());
    let mut done = 0;
    for part in marks(line) {
        words.push_str(&line[done..part.range.start]);
        words.push_str(part.words);
        if let Mark::Link(address) = part.mark
            && address != part.words
        {
            let _infallible = write!(words, " <{address}>");
        }
        done = part.range.end;
    }
    words.push_str(&line[done..]);
    words
}

fn page(text: &str) -> String {
    let mut page = String::with_capacity(text.len() * 2);
    let mut open: Option<LineKind> = None;
    let mut is_first = true;
    let mut next = 1;
    for line in text.split('\n') {
        let (kind, words) = kind_of(line);
        if open != Some(kind) {
            page.push_str(open.map_or("", closing));
            page.push_str(opening(kind));
            open = Some(kind);
            next = 1;
            is_first = true;
        }
        let words = marked_up(words);
        let _infallible = match kind {
            LineKind::Number => {
                // The count goes on as it was typed.
                let number = number_of(line).unwrap_or(next);
                let is_next = std::mem::replace(&mut next, number + 1) == number;
                if is_next {
                    write!(page, "<li>{words}</li>")
                } else {
                    write!(page, "<li value=\"{number}\">{words}</li>")
                }
            }
            LineKind::Bullet => write!(page, "<li>{words}</li>"),
            LineKind::Words | LineKind::Quote if is_first => write!(page, "{words}"),
            LineKind::Words | LineKind::Quote => write!(page, "<br>\n{words}"),
        };
        is_first = false;
    }
    page.push_str(open.map_or("", closing));
    page
}

fn number_of(line: &str) -> Option<u32> {
    let line = line.trim_start();
    let end = line.find(|sign: char| !sign.is_ascii_digit())?;
    line[..end].parse().ok()
}

fn opening(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Words => "<div>",
        LineKind::Bullet => "<ul>",
        LineKind::Number => "<ol>",
        LineKind::Quote => {
            "<blockquote style=\"margin:0 0 0 8px;border-left:2px solid #c4c9d1;padding-left:12px\">"
        }
    }
}

fn closing(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Words => "</div>\n",
        LineKind::Bullet => "</ul>\n",
        LineKind::Number => "</ol>\n",
        LineKind::Quote => "</blockquote>\n",
    }
}

fn marked_up(line: &str) -> String {
    let mut page = String::with_capacity(line.len() * 2);
    let mut done = 0;
    for part in marks(line) {
        escape(&line[done..part.range.start], &mut page);
        let (before, after) = match part.mark {
            Mark::Bold => ("<b>", "</b>"),
            Mark::Link(address) => {
                page.push_str("<a href=\"");
                escape(address, &mut page);
                ("\">", "</a>")
            }
        };
        page.push_str(before);
        escape(part.words, &mut page);
        page.push_str(after);
        done = part.range.end;
    }
    escape(&line[done..], &mut page);
    page
}

fn escape(text: &str, page: &mut String) {
    for sign in text.chars() {
        match sign {
            '&' => page.push_str("&amp;"),
            '<' => page.push_str("&lt;"),
            '>' => page.push_str("&gt;"),
            '"' => page.push_str("&quot;"),
            sign => page.push(sign),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formatted(body: &str) -> Draft {
        let mut draft = Draft {
            body: body.into(),
            ..Draft::default()
        };
        format(&mut draft);
        draft
    }

    #[test]
    fn a_formatted_letter_has_words_without_signs_and_a_page() {
        let draft =
            formatted("**Hello** <b>\n- one\n- [two](https://a.example/?x=1&y=2)\n> they said");
        assert_eq!(
            draft.body,
            "Hello <b>\n- one\n- two <https://a.example/?x=1&y=2>\n> they said"
        );
        let page = draft.html.expect("it is formatted").markup;
        assert!(page.starts_with("<div><b>Hello</b> &lt;b&gt;</div>\n<ul><li>one</li>"));
        assert!(page.contains("<a href=\"https://a.example/?x=1&amp;y=2\">two</a>"));
        assert!(page.contains(">they said</blockquote>"));
    }

    #[test]
    fn a_list_counts_as_it_was_typed() {
        let page = formatted("About\n3. price\n4. date\n7) place").html;
        let page = page.expect("it is formatted").markup;
        assert!(page.contains(
            "<ol><li value=\"3\">price</li><li>date</li><li value=\"7\">place</li></ol>"
        ));
    }

    #[test]
    fn a_plain_letter_stays_plain() {
        let draft = formatted("Hello,\n\n2 * 3 * 4 is 24");
        assert_eq!(draft.html, None);
        assert_eq!(draft.body, "Hello,\n\n2 * 3 * 4 is 24");
    }
}
