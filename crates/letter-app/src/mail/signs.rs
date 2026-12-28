//! Headings and links of a text version. The links are those of the text and,
//! where the design is known, those that stand on words there.

use std::ops::Range;

use gpui::{App, FontWeight, HighlightStyle, SharedString, StyledText, combine_highlights};
use letter_core::{Alternative, AlternativeKind};
use letter_html::{Outline, OutlineKind};

use super::letters::is_same_address;
use crate::shared::ui::{link_ranges, link_style};

/// What stands out in a text, in reading order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signs {
    headings: Vec<Range<usize>>,
    /// Words, and the address they lead to.
    links: Vec<(Range<usize>, String)>,
    /// Words and addresses of the design that the text does not have.
    missing: Vec<(String, String)>,
}

impl Signs {
    /// Only addresses that are written out.
    pub fn plain(text: &str) -> Self {
        let links = link_ranges(text).into_iter();
        Self {
            headings: Vec::new(),
            links: links
                .map(|range| (range.clone(), text[range].to_owned()))
                .collect(),
            missing: Vec::new(),
        }
    }

    pub fn of(shown: &Alternative, outline: &Outline) -> Self {
        let mut signs = Self::plain(&shown.text);
        for (item, place) in outline.places_in(&shown.text) {
            match &item.kind {
                OutlineKind::Heading(_) => signs.headings.push(place),
                // A text that the sender wrote apart may use the same words for
                // something else.
                OutlineKind::Link(address)
                    if shown.kind == AlternativeKind::Html && !address.is_empty() =>
                {
                    signs
                        .links
                        .retain(|(range, _)| range.end <= place.start || place.end <= range.start);
                    signs.links.push((place, address.clone()));
                }
                _ => {}
            }
        }
        signs.links.sort_by_key(|(range, _)| range.start);
        for item in &outline.items {
            if let OutlineKind::Link(address) = &item.kind
                && !address.is_empty()
                && !signs.leads_to(address)
            {
                let words = Some(&item.text).filter(|words| !words.is_empty());
                let words = words.unwrap_or(address).clone();
                signs.missing.push((words, address.clone()));
            }
        }
        signs
    }

    fn leads_to(&self, address: &str) -> bool {
        let written = self.links.iter().map(|(_, known)| known);
        let missing = self.missing.iter().map(|(_, known)| known);
        written
            .chain(missing)
            .any(|known| known == address || is_same_address(known, address))
    }

    /// The missing links as a text of its own below a heading.
    pub fn missing(&self, heading: &str) -> Option<(String, Self)> {
        let mut text = heading.to_owned();
        let mut signs = Self {
            headings: std::iter::once(0..heading.len()).collect(),
            ..Self::default()
        };
        for (words, address) in &self.missing {
            text.push('\n');
            let start = text.len();
            text.push_str(words);
            signs.links.push((start..text.len(), address.clone()));
        }
        (!self.missing.is_empty()).then_some((text, signs))
    }

    /// Those that stand in a part of the text, counted from its beginning.
    pub fn within(&self, part: &Range<usize>) -> Self {
        let inside = |range: &Range<usize>| {
            (part.start <= range.start && range.end <= part.end)
                .then(|| range.start - part.start..range.end - part.start)
        };
        let links = self.links.iter();
        Self {
            headings: self.headings.iter().filter_map(inside).collect(),
            links: links
                .filter_map(|(range, address)| Some((inside(range)?, address.clone())))
                .collect(),
            missing: Vec::new(),
        }
    }

    pub fn styled(&self, text: SharedString, cx: &App) -> StyledText {
        let style = link_style(cx);
        let links = self.links.iter().map(|(range, _)| (range.clone(), style));
        let heading = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let headings = self.headings.iter().map(|range| (range.clone(), heading));
        let highlights: Vec<_> = combine_highlights(headings, links).collect();
        StyledText::new(text).with_highlights(highlights)
    }

    pub fn ranges(&self) -> Vec<Range<usize>> {
        self.links.iter().map(|(range, _)| range.clone()).collect()
    }

    pub fn count(&self) -> usize {
        self.links.len()
    }

    pub fn range(&self, link: usize) -> Option<Range<usize>> {
        self.links.get(link).map(|(range, _)| range.clone())
    }

    pub fn address(&self, link: usize) -> Option<&str> {
        self.links.get(link).map(|(_, address)| address.as_str())
    }

    /// The address below a letter of the text.
    pub fn address_at(&self, letter: usize) -> Option<&str> {
        let mut links = self.links.iter();
        let (_, address) = links.find(|(range, _)| range.contains(&letter))?;
        Some(address)
    }
}

#[cfg(test)]
mod tests {
    use letter_html::OutlineItem;

    use super::*;

    fn outline() -> Outline {
        let item = |kind, text: &str| OutlineItem {
            kind,
            text: text.into(),
            areas: Vec::new(),
        };
        let link = |address: &str| OutlineKind::Link(address.into());
        Outline {
            items: vec![
                item(OutlineKind::Heading(1), "Your order"),
                item(link("https://shop.example/order"), "See it"),
                item(link("https://shop.example/"), "Shop"),
            ],
        }
    }

    #[test]
    fn no_link_of_the_design_is_lost_in_the_text() {
        let text = "Your order\nSee it: https://shop.example";
        let html = Signs::of(&Alternative::whole(AlternativeKind::Html, text), &outline());
        assert_eq!(html.headings.first(), Some(&(0..10)));
        assert_eq!(html.address_at(12), Some("https://shop.example/order"));
        assert_eq!(html.missing("Links"), None);

        // The words of a text that was written apart are not trusted.
        let plain = Signs::of(
            &Alternative::whole(AlternativeKind::Plain, text),
            &outline(),
        );
        assert_eq!(plain.address_at(12), None);
        let (words, signs) = plain.missing("Links").expect("one link");
        assert_eq!(words, "Links\nSee it");
        assert_eq!(signs.address(0), Some("https://shop.example/order"));
    }
}
