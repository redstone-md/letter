//! The text of a message in passages: what is new stays open, what only
//! repeats is folded.

use std::ops::Range;

use gpui::{Context, Div, SharedString, div, prelude::*, px};
use letter_core::{Alternative, SectionKind};
use letter_mail::MessageId;

use super::{Reader, marked_text::Marked, signs::Signs};
use crate::shared::{
    palette::Palette,
    plural::plural,
    ui::{IconName, TypeScale, dp, icon, inner_ring},
};

/// A piece of the text, without the blank lines around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub kind: SectionKind,
    pub range: Range<usize>,
}

impl Passage {
    /// Never empty for a text that has words.
    pub fn all_of(text: &Alternative) -> Vec<Self> {
        let trimmed = |kind, start: usize, end: usize| {
            let piece = text.text.get(start..end)?;
            let start = end - piece.trim_start_matches(['\n', '\r']).len();
            let end = start + text.text.get(start..end)?.trim_end().len();
            (start < end).then_some(Self {
                kind,
                range: start..end,
            })
        };
        let sections = text.sections.iter();
        let pieces: Vec<_> = sections
            .filter_map(|part| trimmed(part.kind, part.start, part.end))
            .collect();
        let has_news = pieces.iter().any(|piece| piece.kind == SectionKind::Newest);
        if has_news {
            return pieces;
        }
        // A mail that only quotes or forwards would open empty.
        let whole = trimmed(SectionKind::Newest, 0, text.text.len());
        whole.into_iter().collect()
    }

    /// Only repeats, or is the text of somebody else.
    pub fn folds(&self) -> bool {
        matches!(self.kind, SectionKind::Quoted | SectionKind::Evidence)
    }
}

impl Reader {
    /// `text` in the version that is shown, with the marks that belong to it.
    pub(super) fn passages(
        &self,
        message: MessageId,
        text: &Alternative,
        marks: &[Marked],
        signs: &Signs,
        cx: &Context<Self>,
    ) -> Div {
        let passages = Passage::all_of(text).into_iter().enumerate();
        div()
            .flex()
            .flex_col()
            .gap(dp(14.))
            .type_letter()
            .children(passages.map(|(index, passage)| {
                let inside: Vec<_> = marks
                    .iter()
                    .filter(|mark| {
                        passage.range.start <= mark.range.start
                            && mark.range.start < passage.range.end
                    })
                    .map(|mark| Marked {
                        range: mark.range.start - passage.range.start
                            ..mark.range.end.min(passage.range.end) - passage.range.start,
                        ..mark.clone()
                    })
                    .collect();
                let key = (message, index);
                let is_open = !passage.folds()
                    || self.unfolded_passages.contains(&key)
                    || inside.iter().any(|mark| mark.is_active);
                let words = &text.text[passage.range.clone()];
                div()
                    .when(passage.folds(), |this| {
                        this.child(Self::fold(key, passage.kind, words, is_open, cx))
                    })
                    .when(is_open, |this| {
                        let signs = signs.within(&passage.range);
                        let id = SharedString::from(format!("passage-{}-{index}", message.0));
                        let words =
                            self.marked_text(id, message, words.to_owned(), inside, signs, cx);
                        this.child(words.when(passage.kind != SectionKind::Newest, |this| {
                            this.text_color(Palette::of(cx).muted)
                        }))
                    })
            }))
    }

    fn fold(
        key: (MessageId, usize),
        kind: SectionKind,
        words: &str,
        is_open: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let count = words.lines().count() as u64;
        let label = if kind == SectionKind::Evidence {
            plural("fold.evidence", count)
        } else {
            plural("fold.quoted", count)
        };
        let arrow = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        div()
            .id(("fold", key.0.0 as u64 * 1000 + key.1 as u64))
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .h(dp(28.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(6.))
            .type_body()
            .text_color(palette.muted)
            .tab_index(0)
            .cursor_pointer()
            .hover(|style| style.text_color(palette.text))
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.unfolded_passages.remove(&key) {
                    this.unfolded_passages.insert(key);
                }
                this.translate_open(cx);
                cx.notify();
            }))
            .child(icon(arrow, dp(16.), palette.muted))
            .child(label)
    }
}

#[cfg(test)]
mod tests {
    use letter_core::{AlternativeKind, Section};

    use super::*;

    #[test]
    fn a_text_opens_with_what_is_new_and_never_empty() {
        let mut text = Alternative::whole(AlternativeKind::Plain, "\nYes.\n\n> Coming?\n");
        let section = |kind, start, end| Section { kind, start, end };
        text.sections = vec![
            section(SectionKind::Newest, 0, 7),
            section(SectionKind::Quoted, 7, 17),
        ];

        let found = Passage::all_of(&text);

        let words: Vec<_> = found
            .iter()
            .map(|part| &text.text[part.range.clone()])
            .collect();
        assert_eq!(words, ["Yes.", "> Coming?"]);
        assert!(!found[0].folds() && found[1].folds());

        text.sections = vec![section(SectionKind::Quoted, 0, 17)];
        let found = Passage::all_of(&text);
        assert!(found.len() == 1 && !found[0].folds());
    }
}
