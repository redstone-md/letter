//! Remote pictures of a page that shall travel with it from now on.

use std::collections::{HashMap, HashSet};

use crate::{
    domain::message::{HtmlBody, InlineImage},
    infrastructure::parsing::html::lexer::{Lexer, Token, resolve},
};

/// A page with more pictures than this is no letter that somebody answers.
const MOST: usize = 100;

impl HtmlBody {
    /// The addresses of the pictures that the page loads from the internet,
    /// each once, as far as they stand in picture elements.
    pub fn remote_pictures(&self) -> Vec<String> {
        let mut known = HashSet::new();
        written_addresses(&self.markup)
            .into_iter()
            .map(|(_, address)| address)
            .filter(|address| known.insert(address.clone()))
            .take(MOST)
            .collect()
    }

    /// Takes in pictures that the user has loaded, by their addresses. Whoever
    /// gets the page sees them without asking their server.
    pub fn embed(&mut self, pictures: Vec<(String, Vec<u8>)>) {
        let mut names = HashMap::new();
        for (address, data) in pictures {
            let content_id = format!("loaded-{}@letter", names.len() + 1);
            if names.insert(address, content_id.clone()).is_none() {
                self.images.push(InlineImage { content_id, data });
            }
        }
        let mut page = String::with_capacity(self.markup.len());
        let mut copied = 0;
        for ((start, len), address) in written_addresses(&self.markup) {
            if let Some(name) = names.get(&address) {
                page.push_str(&self.markup[copied..start]);
                page.push_str("cid:");
                page.push_str(name);
                copied = start + len;
            }
        }
        page.push_str(&self.markup[copied..]);
        self.markup = page;
    }
}

/// Where each address stands in the page, as its first byte and its length, and
/// what it means.
fn written_addresses(page: &str) -> Vec<((usize, usize), String)> {
    let mut found = Vec::new();
    for token in Lexer::new(page) {
        let Token::Open(tag) = token else {
            continue;
        };
        let written = tag.written("src").filter(|_| tag.name == "img");
        let Some(written) = written else {
            continue;
        };
        let address = resolve(written, true).trim().to_owned();
        let is_remote = ["http://", "https://"].iter().any(|scheme| {
            let start = address.get(..scheme.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        });
        if is_remote {
            let start = written.as_ptr().addr() - page.as_ptr().addr();
            found.push(((start, written.len()), address));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_picture_travels_and_the_others_stay_remote() {
        let mut page = HtmlBody {
            markup: "<p>1 < 2</p><IMG src='https://a.example/x?a=1&amp;b=2'>\
                <img src=\"https://a.example/other.png\"><img src=cid:own>\
                <img src='https://a.example/x?a=1&amp;b=2'>"
                .into(),
            images: Vec::new(),
        };
        let wanted = page.remote_pictures();
        assert_eq!(
            wanted,
            ["https://a.example/x?a=1&b=2", "https://a.example/other.png"]
        );

        page.embed(vec![(wanted[0].clone(), vec![1])]);

        assert_eq!(page.markup.matches("cid:loaded-1@letter").count(), 2);
        assert!(page.markup.contains("https://a.example/other.png"));
        assert!(page.markup.starts_with("<p>1 < 2</p><IMG"));
        assert_eq!(page.images.len(), 1);
    }
}
