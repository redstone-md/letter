//! What a message may ask of the page engine.

use blitz_dom::BaseDocument;
use thiserror::Error;

const LARGEST_MARKUP: usize = 8 * 1024 * 1024;
/// Far beyond real mail, and safe for the stack of a page.
const DEEPEST: usize = 512;
/// The time grows evenly with them, and so many take one or two seconds.
const MOST_NODES: usize = 50_000;
/// A selector like `a ~ b` or `:nth-child` tries an element with all before it,
/// and the engine counts those anew each time: the time grows with the cube of
/// the number of siblings. One such rule for 2000 of them takes half a second.
const MOST_SIBLING_WORK: u64 = 2000 * 2000 * 2000;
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
    #[error("the styles compare too many siblings")]
    TooManySiblings,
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

/// How many selectors of a style compare an element with its siblings. Roughly:
/// what may be written with an escape is counted too.
pub(crate) fn sibling_rules(css: &str) -> usize {
    let css = css.to_ascii_lowercase();
    let bytes = css.as_bytes();
    let follows = |at: usize, allowed: fn(u8) -> bool| bytes.get(at).is_some_and(|it| allowed(*it));
    let signs = bytes.iter().enumerate().filter(|(at, sign)| match sign {
        // `[class~=x]` compares nothing, and comments have rows of them.
        b'~' => follows(at + 1, |next| next != b'=' && next != b'~'),
        b'\\' => follows(at + 1, |next| next.is_ascii_hexdigit()),
        _ => false,
    });
    signs.count() + css.matches("nth-").count() + css.matches("-of-type").count()
}

/// The rules in the styles that stand in the markup.
pub(crate) fn sibling_rules_within(markup: &str) -> usize {
    let markup = markup.to_ascii_lowercase();
    let styles = markup.split("<style").skip(1);
    styles
        .map(|style| sibling_rules(style.split("</style").next().unwrap_or_default()))
        .sum()
}

/// Refuses styles that would take minutes. `cubes` is the answer of
/// [`check_tree`].
pub(crate) fn check_siblings(rules: usize, cubes: u64) -> Result<(), PageError> {
    let work = cubes.saturating_mul(rules as u64);
    if work > MOST_SIBLING_WORK {
        return Err(PageError::TooManySiblings);
    }
    Ok(())
}

/// Refuses a page that would overflow the stack or keep a core busy for long
/// when it is laid out. Returns the sum of the cubes of the numbers of siblings.
pub(crate) fn check_tree(document: &BaseDocument) -> Result<u64, PageError> {
    // Layout is recursive, so the depth is measured without recursion.
    let mut nodes = 0;
    let mut cubes = 0_u64;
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
            cubes = cubes.saturating_add((node.children.len() as u64).pow(3));
            open.extend(node.children.iter().map(|child| (*child, level + 1)));
        }
    }
    Ok(cubes)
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
