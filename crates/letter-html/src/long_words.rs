//! Addresses and keys without a space. One of them must not make a whole design
//! wider than the window.

use blitz_dom::{BaseDocument, LocalName, NodeData, QualName, ns};

/// The longest words that people write are shorter.
const LONG: usize = 32;
const MARK: &str = "data-letter-long-word";

/// Under the rules of the sender, and only for texts with such a word: narrow
/// tables would break usual words as well.
pub(crate) const BROKEN: &str = "[data-letter-long-word] { overflow-wrap: anywhere; }";

pub(crate) fn mark(document: &mut BaseDocument) {
    let has_long_word = |text: &str| {
        let mut words = text.split_whitespace();
        words.any(|word| word.len() > LONG && word.chars().count() > LONG)
    };
    let mut parents = Vec::new();
    document.visit(|_, node| {
        if let NodeData::Text(text) = &node.data
            && has_long_word(&text.content)
        {
            parents.extend(node.parent);
        }
    });
    let name = QualName::new(None, ns!(), LocalName::from(MARK));
    let mut change = document.mutate();
    for parent in parents {
        change.set_attribute(parent, name.clone(), "");
    }
}
