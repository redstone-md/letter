use std::ops::Range;

use super::ports::Engine;
use crate::domain::{
    catalogue::LanguagePair,
    error::TranslationError,
    masks::{Masked, is_mark, places_of_marks},
    order::{Paragraph, Translated},
    sentences::sentences,
};

/// Sentences between two chances to stop. Most wait for the engine anyway, but
/// one without words does not.
const AT_ONCE: usize = 16;

/// Translates a paragraph sentence by sentence. A sentence whose translation
/// lost or changed something stays as it was written.
pub async fn translate_paragraph(
    engine: &mut dyn Engine,
    pair: &LanguagePair,
    index: usize,
    paragraph: &Paragraph,
) -> Result<Translated, TranslationError> {
    let source = paragraph.text.as_str();
    let masked = Masked::new(source, pair);
    let links: Vec<_> = paragraph
        .links
        .iter()
        .map(|link| masked.cover(link))
        .collect();
    let mut result = Translated {
        index,
        text: String::with_capacity(source.len()),
        links: vec![None; links.len()],
        kept: 0,
    };
    let mut done = 0;
    for (count, sentence) in sentences(masked.text()).into_iter().enumerate() {
        if count % AT_ONCE == AT_ONCE - 1 {
            tokio::task::yield_now().await;
        }
        let original = masked.behind(sentence.clone());
        result.text.push_str(&source[done..original.start]);
        done = original.end;
        let start = result.text.len();

        let touched: Vec<_> = within(&links, &sentence).collect();
        let ranges: Vec<_> = touched.iter().map(|(_, range)| range.clone()).collect();
        let text = &masked.text()[sentence.clone()];
        let translated = if has_words(text) {
            let mut answer = engine.sentence(text, &ranges).await?;
            answer.ranges.resize(ranges.len(), None);
            let mut marks = places_of_marks(&answer.text);
            for (range, place) in ranges.iter().zip(&mut answer.ranges) {
                // The words of a link are often its address, and a mark needs
                // no guess.
                let name = &text[range.clone()];
                if is_mark(name) {
                    *place = marks.remove(name);
                }
            }
            masked
                .restore(&sentence, &answer.text, &mut answer.ranges)
                .filter(|text| !text.trim().is_empty())
                .map(|text| (text, answer.ranges))
        } else {
            None
        };
        let (text, places) = translated.unwrap_or_else(|| {
            result.kept += usize::from(has_words(text));
            let place = |(link, _): &(usize, _)| {
                let link: &Range<usize> = &paragraph.links[*link];
                let from = link.start.max(original.start) - original.start;
                Some(from..link.end.min(original.end) - original.start)
            };
            let places = touched.iter().map(place).collect();
            (source[original.clone()].to_owned(), places)
        });
        result.text.push_str(&text);
        for ((link, _), place) in touched.iter().zip(places) {
            let Some(place) = place else { continue };
            let place = start + place.start..start + place.end;
            let whole = &mut result.links[*link];
            // A link over two sentences.
            let from = whole.as_ref().map_or(place.start, |whole| whole.start);
            *whole = Some(from..place.end);
        }
    }
    result.text.push_str(&source[done..]);
    Ok(result)
}

/// The links that touch a sentence, with their places in it. They are in order
/// and apart from each other.
fn within<'a>(
    links: &'a [Range<usize>],
    sentence: &'a Range<usize>,
) -> impl Iterator<Item = (usize, Range<usize>)> + 'a {
    let first = links.partition_point(|link| link.end <= sentence.start);
    let touched = links.iter().enumerate().skip(first);
    let touched = touched.take_while(|(_, link)| link.start < sentence.end);
    touched.filter_map(|(index, link)| {
        let start = link.start.max(sentence.start);
        let end = link.end.min(sentence.end);
        (start < end).then(|| (index, start - sentence.start..end - sentence.start))
    })
}

/// Whether anything but marks, figures and signs is there.
fn has_words(text: &str) -> bool {
    text.split(|sign: char| !sign.is_alphanumeric())
        .any(|word| !is_mark(word) && word.contains(char::is_alphabetic))
}
