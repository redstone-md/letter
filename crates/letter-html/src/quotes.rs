//! Earlier messages that mail clients repeat below an answer.

use std::collections::HashSet;

use blitz_dom::{BaseDocument, LocalName, QualName, ns};

/// Outlook starts them with an element, and all that follows it is quoted.
const STARTS: &str = "#appendonsend, #divRplyFwdMsg";
const FOLLOWS: &str = "data-letter-quoted";

pub(crate) const HIDDEN: &str = "
    .gmail_quote, .gmail_quote_container, .yahoo_quoted, .moz-cite-prefix,
    blockquote[type=cite], #divRplyFwdMsg, [data-letter-quoted],
    #mail-editor-reference-message-container
        { display: none !important; }
";

pub(crate) fn has_quotes(markup: &str) -> bool {
    [
        "gmail_quote",
        "yahoo_quoted",
        "moz-cite-prefix",
        "type=\"cite\"",
        "appendonsend",
        "divRplyFwdMsg",
        "mail-editor-reference-message-container",
    ]
    .iter()
    .any(|sign| markup.contains(sign))
}

/// Marks what follows a start. A selector could say it (`#appendonsend ~ *`),
/// but the engine tries such a one for every element with all before it, and
/// that is minutes for a long letter.
pub(crate) fn mark(document: &mut BaseDocument) {
    let starts = document.query_selector_all(STARTS).unwrap_or_default();
    let mut parents = HashSet::new();
    let mut quoted = Vec::new();
    for start in starts {
        let parent = document.get_node(start).and_then(|node| node.parent);
        let Some(parent) = parent.filter(|parent| parents.insert(*parent)) else {
            continue;
        };
        if let Some(parent) = document.get_node(parent) {
            let followers = parent.children.iter().skip_while(|child| **child != start);
            let elements = followers
                .skip(1)
                .filter(|child| document.get_node(**child).is_some_and(|it| it.is_element()));
            quoted.extend(elements.copied());
        }
    }
    let name = QualName::new(None, ns!(), LocalName::from(FOLLOWS));
    let mut change = document.mutate();
    for node in quoted {
        change.set_attribute(node, name.clone(), "");
    }
}
