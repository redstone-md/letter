//! Links that may be opened. Anything but a web or mail address is no link.

use blitz_dom::{BaseDocument, Node, NodeId, local_name};
use url::Url;

/// What a link leads to. The outer `None` says that the node is not a link, the
/// inner one that its address must not be opened.
pub(crate) fn address(node: &Node) -> Option<Option<String>> {
    let is_link = node.data.is_element_with_tag_name(&local_name!("a"));
    let target = is_link.then(|| node.attr(local_name!("href"))).flatten()?;
    let url = Url::parse(target.trim()).ok();
    let url = url.filter(|url| matches!(url.scheme(), "http" | "https" | "mailto"));
    Some(url.map(Into::into))
}

/// The address of the link that a node stands in.
pub(crate) fn around(document: &BaseDocument, node: NodeId) -> Option<String> {
    let mut current = document.get_node(node)?;
    loop {
        if let Some(address) = address(current) {
            return address;
        }
        current = document.get_node(current.parent?)?;
    }
}
