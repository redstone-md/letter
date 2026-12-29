use std::ops::Range;

use blitz_dom::{BaseDocument, NodeId, local_name};
use letter_core::is_invisible;

use crate::{
    links,
    page::Area,
    phrase::in_order,
    shown::{Lines, Piece, Shown},
};

/// What a page says, in reading order, for a screen reader and for tests. Text
/// that the page hides is not in it.
///
/// A paragraph ends where a link begins, and goes on after it. A heading is
/// always whole; links in it follow it as items of their own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    pub items: Vec<OutlineItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutlineItem {
    pub kind: OutlineKind,
    /// What is read aloud: the words, or what the sender says about a picture.
    pub text: String,
    /// Where it stands, one area for each line. A picture that is not loaded may
    /// take no room and have none.
    pub areas: Vec<Area>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutlineKind {
    /// From 1 to 6.
    Heading(u8),
    Text,
    ListEntry,
    /// With its address, which `PageEvent::Open` would bring. A link around
    /// pictures says what the sender says about them, and that may be nothing.
    Link(String),
    /// Without the text of the sender it is a picture that nobody can describe.
    Picture,
}

/// What the pieces of one item have in common.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Whole {
    Heading(NodeId, u8),
    Link(NodeId),
    Picture(NodeId),
    Block(NodeId),
}

struct Item {
    whole: Whole,
    kind: OutlineKind,
    text: String,
    /// Where the last words ended in the text of the page.
    end: usize,
    lines: Lines,
}

impl Outline {
    pub(crate) fn read(document: &BaseDocument, shown: &Shown) -> Self {
        let mut items: Vec<Item> = Vec::new();
        // At most a heading and a link in it.
        let mut open: Vec<usize> = Vec::new();
        for piece in &shown.pieces {
            let description = piece
                .line
                .is_none()
                .then(|| description(document, piece.node));
            let wholes = wholes(piece, description.as_deref());
            open.retain(|index| wholes.contains(&items[*index].whole));
            for whole in wholes {
                let known = open.iter().find(|index| items[**index].whole == whole);
                let index = known.copied().unwrap_or(items.len());
                if index == items.len() {
                    items.push(Item::new(document, whole, piece));
                    open.push(index);
                }
                items[index].add(shown, piece, description.as_deref());
            }
        }
        let items = items.into_iter().map(Item::finish);
        // Between two boxes there may be nothing but a space.
        let says_something = |item: &OutlineItem| {
            !item.text.is_empty()
                || matches!(item.kind, OutlineKind::Link(_) | OutlineKind::Picture)
        };
        Self {
            items: items.filter(says_something).collect(),
        }
    }

    /// Where the headings and links stand in the text version of the same mail,
    /// in reading order.
    pub fn places_in(&self, text: &str) -> Vec<(&OutlineItem, Range<usize>)> {
        let is_heading = |item: &OutlineItem| matches!(item.kind, OutlineKind::Heading(_));
        let is_wanted =
            |item: &&OutlineItem| is_heading(item) || matches!(item.kind, OutlineKind::Link(_));
        let wanted = || self.items.iter().filter(is_wanted);
        // Links in a heading follow it as items of their own.
        let words = wanted().map(|item| (item.text.as_str(), is_heading(item)));
        let places = wanted().zip(in_order(words, text));
        places
            .filter_map(|(item, place)| Some((item, place?)))
            .collect()
    }

    pub(crate) fn into_links(self) -> impl Iterator<Item = OutlineItem> {
        let items = self.items.into_iter();
        items.filter(|item| matches!(item.kind, OutlineKind::Link(_)))
    }
}

/// Everything that a piece is read as.
fn wholes(piece: &Piece, description: Option<&str>) -> Vec<Whole> {
    let standing = piece.standing;
    let heading = standing
        .heading
        .map(|(id, level)| Whole::Heading(id, level));
    let mut wholes: Vec<_> = heading
        .into_iter()
        .chain(standing.link.map(Whole::Link))
        .collect();
    match piece.line {
        Some((block, _)) if wholes.is_empty() => wholes.push(Whole::Block(block)),
        None if wholes.is_empty() || (standing.link.is_none() && description == Some("")) => {
            wholes.push(Whole::Picture(piece.node));
        }
        _ => {}
    }
    wholes
}

fn description(document: &BaseDocument, picture: NodeId) -> String {
    let words = document
        .get_node(picture)
        .and_then(|node| node.attr(local_name!("alt")));
    let mut text = String::new();
    say(&mut text, words.unwrap_or_default());
    text.trim_end().to_owned()
}

impl Item {
    fn new(document: &BaseDocument, whole: Whole, piece: &Piece) -> Self {
        let kind = match whole {
            Whole::Heading(_, level) => OutlineKind::Heading(level),
            Whole::Link(id) => {
                let address = document.get_node(id).and_then(links::address).flatten();
                OutlineKind::Link(address.unwrap_or_default())
            }
            Whole::Picture(_) => OutlineKind::Picture,
            Whole::Block(_) if piece.standing.is_in_list => OutlineKind::ListEntry,
            Whole::Block(_) => OutlineKind::Text,
        };
        Self {
            whole,
            kind,
            text: String::new(),
            end: piece.text.start,
            lines: Lines::default(),
        }
    }

    fn add(&mut self, shown: &Shown, piece: &Piece, description: Option<&str>) {
        let between = &shown.text[self.end..piece.text.start];
        let is_apart = description.is_some() || between.contains(char::is_whitespace);
        if is_apart {
            say(&mut self.text, " ");
        }
        say(&mut self.text, &shown.text[piece.text.clone()]);
        if let Some(description) = description {
            say(&mut self.text, description);
            say(&mut self.text, " ");
        }
        self.end = piece.text.end;
        if piece.area.has_room() {
            self.lines.add(piece.line, piece.area);
        }
    }

    fn finish(mut self) -> OutlineItem {
        self.text.truncate(self.text.trim_end().len());
        if self.text.chars().all(is_unheard) {
            self.text.clear();
        }
        OutlineItem {
            kind: self.kind,
            text: self.text,
            areas: self.lines.areas,
        }
    }
}

/// Adds words with single spaces, and without signs that turn the direction of
/// writing: with them an address reads as another one.
fn say(text: &mut String, words: &str) {
    for letter in words.chars() {
        if letter.is_whitespace() || letter == '\u{fffc}' {
            if !text.is_empty() && !text.ends_with(' ') {
                text.push(' ');
            }
        } else if !turns_direction(letter) {
            text.push(letter);
        }
    }
}

fn turns_direction(letter: char) -> bool {
    matches!(letter, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Senders fill the preview line of a message with such signs.
fn is_unheard(letter: char) -> bool {
    letter.is_whitespace() || is_invisible(letter)
}
