use std::{ops::Range, sync::LazyLock};

use gpui::{
    App, Div, ElementId, HighlightStyle, InteractiveText, SharedString, StyledText, UnderlineStyle,
    div, prelude::*, px,
};
use regex::Regex;

use super::FilledIn;
use crate::shared::{palette::Palette, web_page::open_page};

static LINK: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "the pattern is a constant")]
    Regex::new(r#"https?://[^\s<>"']+[^\s<>"'.,;:!?)\]]"#).unwrap()
});

/// Where web addresses stand in a text.
pub fn link_ranges(text: &str) -> Vec<Range<usize>> {
    LINK.find_iter(text).map(|link| link.range()).collect()
}

pub fn link_style(cx: &App) -> HighlightStyle {
    let accent = Palette::of(cx).accent;
    HighlightStyle {
        color: Some(accent),
        underline: Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(accent.opacity(0.4)),
            wavy: false,
        }),
        ..HighlightStyle::default()
    }
}

/// Message text whose web addresses open in the browser. The visible text is
/// the real address, so a link cannot disguise where it leads.
pub fn linked_text(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    filled: &FilledIn,
    cx: &App,
) -> Div {
    let text: SharedString = text.into();
    let (ranges, style) = (link_ranges(&text), link_style(cx));
    let highlights = ranges.iter().map(|range| (range.clone(), style));
    let styled = StyledText::new(text.clone()).with_highlights(highlights.collect::<Vec<_>>());
    let dots = filled.dots(styled.layout(), &text);
    let targets: Vec<String> = ranges
        .iter()
        .map(|range| text[range.clone()].to_owned())
        .collect();
    let words = InteractiveText::new(id, styled)
        .tooltip(filled.tooltip())
        .on_click(ranges, move |index, _, cx| {
            if let Some(target) = targets.get(index) {
                open_page(target, cx);
            }
        });
    div().relative().children(dots).child(words)
}
