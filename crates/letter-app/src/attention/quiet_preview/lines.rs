//! The right side of the preview: which texts become quiet, what stays in
//! sight, and what must stand in every such mail.

use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*};
use rust_i18n::t;

use super::{
    choice::Choice,
    sheet::{QuietSheet, Stage},
};
use crate::{
    app::triage::RehearsedText,
    shared::{palette::Palette, plural::plural, ui::dp},
};

impl QuietSheet {
    pub(super) fn line_side(&self, choice: &Choice, cx: &mut Context<Self>) -> Div {
        let lines = div()
            .id("quiet-lines")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.lines_scroll)
            .flex()
            .flex_col()
            .pb(dp(16.))
            .children(self.children(choice, cx));
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.lines_smooth.wrap_faded(lines, Palette::of(cx).surface))
    }

    /// Lines and the headings between them.
    fn children(&self, choice: &Choice, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let texts = &choice.rehearsal.texts;
        let mut children = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            if is_first_other(texts, index) {
                children.push(heading(t!("quiet.other_mail").into_owned()));
            }
            children.push(self.text_row(choice, index, text, cx));
        }
        if !choice.kept.is_empty() {
            let count = choice.visible() as u64;
            children.push(heading(plural("quiet.stays", count)));
            for kept in &choice.kept {
                children.push(self.kept_row(kept, cx));
            }
        }
        if let Some((index, sentences)) = choice.sentences() {
            children.push(heading(t!("quiet.sentences").into_owned()));
            for sentence in sentences {
                children.push(self.sentence_row(choice, index, sentence, cx));
            }
            if choice.has_changing() {
                let words = t!("quiet.may_differ").into_owned();
                let words = div().text_color(Palette::of(cx).muted).child(words);
                let words = words.flex_none().px(dp(24.)).pt(dp(4.));
                children.push(words.into_any_element());
            }
        }
        if choice.rehearsal.already > 0 {
            let words = plural("quiet.already", choice.rehearsal.already as u64);
            let words = div().text_color(Palette::of(cx).muted).child(words);
            let words = words.flex_none().px(dp(24.)).pt(dp(16.));
            children.push(words.into_any_element());
        }
        if choice.is_possible() {
            children.push(comes_forward(choice, cx));
        }
        children
    }

    /// The line at this place comes after so many headings.
    pub(super) fn scroll_to_line(&self, place: usize) {
        let Stage::Choosing(choice) = &self.stage else {
            return;
        };
        let texts = &choice.rehearsal.texts;
        let others = (0..=place.min(texts.len()))
            .filter(|index| is_first_other(texts, *index))
            .count();
        let kept = choice.kept.len();
        let is_kept = kept > 0 && place >= texts.len();
        let is_sentence = place >= texts.len() + kept;
        let headings = others + usize::from(is_kept) + usize::from(is_sentence);
        self.lines_scroll.scroll_to_item(place + headings);
    }
}

fn is_first_other(texts: &[RehearsedText], index: usize) -> bool {
    let is_other = |index: usize| texts.get(index).is_some_and(|text| !text.is_meant);
    is_other(index) && index.checked_sub(1).is_none_or(|before| !is_other(before))
}

fn heading(words: String) -> AnyElement {
    div()
        .flex_none()
        .px(dp(24.))
        .pt(dp(16.))
        .pb(dp(4.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(words)
        .into_any_element()
}

fn comes_forward(choice: &Choice, cx: &Context<QuietSheet>) -> AnyElement {
    let key = if !choice.has_ticks() {
        "quiet.forward.newsletter"
    } else if choice.has_start() {
        "quiet.forward.trouble"
    } else {
        "quiet.forward.notice"
    };
    div()
        .flex_none()
        .px(dp(24.))
        .pt(dp(16.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(t!("quiet.forward.title").into_owned()),
        )
        .child(
            div()
                .text_color(Palette::of(cx).muted)
                .child(t!(key).into_owned()),
        )
        .into_any_element()
}
