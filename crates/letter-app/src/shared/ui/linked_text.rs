use std::{ops::Range, sync::LazyLock};

use gpui::{
    App, ElementId, HighlightStyle, InteractiveText, SharedString, StyledText, UnderlineStyle, px,
};
use regex::Regex;

use crate::shared::palette::Palette;

static LINK: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "the pattern is a constant")]
    Regex::new(r#"https?://[^\s<>"']+[^\s<>"'.,;:!?)\]]"#).unwrap()
});

/// Message text whose web addresses open in the browser. The visible text is
/// the real address, so a link cannot disguise where it leads.
pub fn linked_text(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    cx: &App,
) -> InteractiveText {
    let text: SharedString = text.into();
    let accent = Palette::of(cx).accent;
    let ranges: Vec<Range<usize>> = LINK.find_iter(&text).map(|link| link.range()).collect();
    let style = HighlightStyle {
        color: Some(accent),
        underline: Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(accent.opacity(0.4)),
            wavy: false,
        }),
        ..HighlightStyle::default()
    };
    let highlights = ranges.iter().map(|range| (range.clone(), style));
    let styled = StyledText::new(text.clone()).with_highlights(highlights.collect::<Vec<_>>());
    let targets: Vec<String> = ranges
        .iter()
        .map(|range| text[range.clone()].to_owned())
        .collect();
    InteractiveText::new(id, styled).on_click(ranges, move |index, _, cx| {
        if let Some(target) = targets.get(index) {
            cx.open_url(target);
        }
    })
}
