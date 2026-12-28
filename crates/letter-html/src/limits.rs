//! What a message may ask of the page engine.

use blitz_dom::BaseDocument;
use thiserror::Error;

const LARGEST_MARKUP: usize = 8 * 1024 * 1024;
/// Far beyond real mail, and safe for the stack of a page.
const DEEPEST: usize = 512;
/// Layout time grows with the square of the number of elements in a line.
const MOST_NODES: usize = 50_000;
/// Parsing time grows with the square of the depth, so hopeless markup is
/// refused before that. Sloppy but real mail leaves a few tags open.
const MOST_UNCLOSED: usize = 2000;

#[derive(Debug, Error)]
pub(crate) enum PageError {
    #[error("the markup is too large")]
    TooLarge,
    #[error("the markup is nested too deeply")]
    TooDeep,
    #[error("the markup has too many elements")]
    Crowded,
}

/// Refuses markup that would take too long to parse.
pub(crate) fn check_markup(markup: &str) -> Result<(), PageError> {
    if markup.len() > LARGEST_MARKUP {
        return Err(PageError::TooLarge);
    }
    if unclosed(markup) > MOST_UNCLOSED {
        return Err(PageError::TooDeep);
    }
    Ok(())
}

/// Refuses a page that would overflow the stack or keep a core busy for minutes
/// when it is laid out.
pub(crate) fn check_tree(document: &BaseDocument) -> Result<(), PageError> {
    // Layout is recursive, so the depth is measured without recursion.
    let mut nodes = 0;
    let mut open = vec![(document.root_node().id, 1)];
    while let Some((id, level)) = open.pop() {
        nodes += 1;
        if level > DEEPEST {
            return Err(PageError::TooDeep);
        }
        if nodes > MOST_NODES {
            return Err(PageError::Crowded);
        }
        if let Some(node) = document.get_node(id) {
            open.extend(node.children.iter().map(|child| (*child, level + 1)));
        }
    }
    Ok(())
}

/// The most elements open at once, roughly: tags that need no closing tag are
/// left out.
fn unclosed(markup: &str) -> usize {
    const NEVER_CLOSED: &[&str] = &[
        "area", "base", "br", "col", "hr", "img", "input", "li", "link", "meta", "option", "p",
        "td", "th", "tr", "wbr",
    ];
    let (mut open, mut most) = (0_usize, 0);
    for tag in markup.split('<').skip(1) {
        let is_closing = tag.starts_with('/');
        let name = tag.trim_start_matches('/');
        let length = name
            .find(|letter: char| !letter.is_ascii_alphanumeric())
            .unwrap_or(name.len());
        let name = &name[..length];
        if name.is_empty()
            || NEVER_CLOSED
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case(name))
        {
            continue;
        }
        open = if is_closing {
            open.saturating_sub(1)
        } else {
            open + 1
        };
        most = most.max(open);
    }
    most
}
