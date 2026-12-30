//! What is said between the text and the lines of the command field: errors in
//! what is typed, and what the search made of it.

use gpui::{Context, Div, div, prelude::*};
use letter_mail::{QueryError, QueryErrorKind, SearchResults};
use rust_i18n::t;

use super::{
    chips::{chip_label, known_values, suggestions, with_words, without},
    field::{COMMANDS_ONLY, CommandField},
    field_view::TEXT_LEFT,
    reach::nothing_words,
};
use crate::shared::{
    palette::Palette,
    phrase::colon,
    plural::plural,
    ui::{Button, TypeScale, dp},
};

/// More buttons would not fit beside the sentence.
const OFFERED: usize = 3;

impl CommandField {
    pub(super) fn error_line(
        &self,
        error: &QueryError,
        text: &str,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let accounts = &self.session.read(cx).accounts;
        let is_unfinished = self.is_unfinished(error, cx);
        if is_unfinished && !suggestions(text, accounts).is_empty() {
            // The ways to go on say more.
            return None;
        }
        let palette = Palette::of(cx);
        let part = &text[error.at.clone()];
        let words = match error.kind {
            QueryErrorKind::UnknownField => t!("command.error.field"),
            QueryErrorKind::UnknownAccount => t!("command.error.account"),
            QueryErrorKind::InvalidDate => t!("command.error.date"),
            QueryErrorKind::MissingValue => t!("command.error.missing"),
            QueryErrorKind::UnknownValue => {
                let values = known_values(part, accounts);
                if values.is_empty() {
                    t!("command.error.case")
                } else {
                    t!("command.error.value", values = values.join(", "))
                }
            }
        };
        let color = if is_unfinished {
            palette.muted
        } else {
            palette.signal
        };
        // The text before the word, unseen, moves the line below it. A long one
        // leaves room for the error.
        let before = text[..error.at.start].to_owned();
        Some(
            div()
                .pl(dp(TEXT_LEFT))
                .pr(dp(18.))
                .pb(dp(8.))
                .flex()
                .flex_none()
                .child(
                    div()
                        .invisible()
                        .max_w(dp(320.))
                        .h(dp(16.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(before),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .type_note()
                        .text_color(color)
                        .child(words.into_owned()),
                ),
        )
    }

    /// The way to the mail with one of the words, for each of them.
    fn each_apart(&self, text: &str, results: &SearchResults, cx: &Context<Self>) -> Vec<Button> {
        let words = results.apart.iter().take(OFFERED).enumerate();
        words
            .map(|(at, word)| {
                let accounts = &self.session.read(cx).accounts;
                let alone = with_words(text, std::slice::from_ref(word), accounts);
                Button::new(("apart", at), t!("command.only", word = word))
                    .small()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_text(&alone, window, cx);
                    }))
            })
            .collect()
    }

    /// What the search did otherwise than it was told, and what would help.
    pub(super) fn notes(&self, text: &str, cx: &Context<Self>) -> Vec<Div> {
        let palette = Palette::of(cx);
        let line = |words: String| {
            div()
                .px(dp(18.))
                .py(dp(4.))
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(12.))
                .text_color(palette.muted)
                .child(div().min_w_0().child(words))
        };
        if let Some(fault) = &self.fault {
            let words = t!("command.failed", reason = fault).into_owned();
            return vec![line(words).text_color(palette.signal)];
        }
        let Some(found) = &self.found else {
            let is_command = text.starts_with(COMMANDS_ONLY) && self.rows.is_empty();
            let words = is_command.then(|| line(t!("command.no_command").into_owned()));
            return words.into_iter().collect();
        };
        let results = &found.results;
        let button = |id: &'static str, label: String, text: String| {
            Button::new(id, label)
                .small()
                .on_click(cx.listener(move |this, _, window, cx| this.set_text(&text, window, cx)))
        };
        let mut notes = Vec::new();
        if !results.apart.is_empty() {
            notes.push(
                line(t!("command.apart").into_owned()).children(self.each_apart(text, results, cx)),
            );
        }
        for word in &results.corrected {
            let instead = word.instead.join(", ");
            let words = match word.is_known {
                true => t!("command.searched_too", word = word.word, instead = instead),
                false => t!("command.corrected", word = word.word, instead = instead),
            };
            notes.push(line(words.into_owned()));
        }
        if !results.left_out.is_empty() {
            let words = t!("command.left_out", words = results.left_out.join(" "));
            notes.push(line(words.into_owned()));
        }
        if results.total == 0
            && results.apart.is_empty()
            && found.beyond.mails.is_empty()
            && !self.is_searching
        {
            notes.push(line(nothing_words(results)));
        }
        if let Some(words) = &results.other_layout {
            let accounts = &self.session.read(cx).accounts;
            let other = with_words(text, words, accounts);
            let question = t!("command.other_layout", words = words.join(" "));
            let take = button("other-layout", t!("command.use").into_owned(), other);
            notes.push(line(question.into_owned()).child(take));
        }
        if let Some(obstacle) = &results.obstacle {
            let known = self.chips.iter().find(|(_, chip)| *chip == obstacle.chip);
            if let Some((at, chip)) = known {
                let label = chip_label(chip, self.session.read(cx));
                let words = t!("command.without_finds", chip = label).into_owned();
                let count = plural("command.mails", obstacle.found_without);
                let label = colon(t!("command.without", chip = label), count);
                let rest = without(text, at.clone());
                notes.push(line(words).child(button("obstacle", label, rest)));
            }
        }
        notes
    }
}
