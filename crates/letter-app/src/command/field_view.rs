//! How the command field looks: the text, its chips, the lines, and how far
//! the search could see.

use gpui::{Context, Div, Stateful, Window, div, prelude::*, px};
use rust_i18n::t;

use super::{
    Close, NextLine, PreviousLine, RunLine, SaveLine,
    asking::{asking_bar, server_words},
    chip_view::removable_chip,
    chips::{Suggestion, chip_label, suggestions, without},
    field::{COMMANDS_ONLY, CommandField},
    item::Target,
    reach::reach_words,
    row_view::{head_line, item_line},
    rows::Row,
};
use crate::{
    shared::{
        keys::shortcut,
        palette::Palette,
        plural::{grouped, plural},
        ui::{Chip as Choice, IconName, TypeScale, Working, dp, float_shadow, icon},
    },
    welcome::tour,
};

const WIDTH: f32 = 800.;
/// From the top of the window, wherever the field was opened.
pub const TOP: f32 = 88.;
/// The text begins here, and errors stand below their words.
pub(super) const TEXT_LEFT: f32 = 46.;

impl CommandField {
    fn input_line(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div()
            .h(dp(52.))
            .pl(dp(18.))
            .pr(dp(18.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(12.))
            .child(icon(IconName::Search, dp(16.), palette.muted))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .children(
                self.is_first_search()
                    .then(|| Working::new("command-searching", t!("command.searching")).patient()),
            )
            .children(self.count_words().map(|words| {
                div()
                    .flex_none()
                    .type_note()
                    .text_color(palette.muted)
                    .child(words)
            }))
    }

    /// Whether nothing stands here yet that the answer would replace.
    fn is_first_search(&self) -> bool {
        self.is_searching && self.found.is_none()
    }

    /// `412 mails, 9 accounts`.
    fn count_words(&self) -> Option<String> {
        let results = &self.found.as_ref()?.results;
        if results.total == 0 {
            return None;
        }
        let mails = if results.has_more {
            t!("command.more_than", count = grouped(results.total)).into_owned()
        } else {
            plural("command.mails", results.total)
        };
        let accounts = plural("command.accounts", results.accounts.len() as u64);
        Some(format!("{mails}, {accounts}"))
    }

    /// The chips of the text, which a click takes out, and ways to go on.
    fn chip_line(&self, text: &str, cx: &Context<Self>) -> Option<Div> {
        if text.starts_with(COMMANDS_ONLY) {
            return None;
        }
        let session = self.session.read(cx);
        let chips = self.chips.iter().enumerate().map(|(index, (at, chip))| {
            let rest = without(text, at.clone());
            let label = chip_label(chip, session);
            let remove = cx.listener(move |this, _, window, cx| this.set_text(&rest, window, cx));
            removable_chip(("chip", index), label, remove, cx).into_any_element()
        });
        let mut ways = suggestions(text, &session.accounts);
        if text.trim().is_empty() {
            ways.push(Suggestion {
                label: format!("{COMMANDS_ONLY} {}", t!("command.commands_only")),
                text: COMMANDS_ONLY.to_string(),
            });
        }
        let ways = ways.into_iter().enumerate().map(|(index, way)| {
            let go_on =
                cx.listener(move |this, _, window, cx| this.set_text(&way.text, window, cx));
            let way = Choice::new(("way", index), way.label, false, go_on);
            way.outlined().into_any_element()
        });
        let all: Vec<_> = chips.chain(ways).collect();
        (!all.is_empty()).then(|| {
            div()
                .px(dp(14.))
                .pb(dp(10.))
                .flex()
                .flex_none()
                .flex_wrap()
                .gap(dp(4.))
                .children(all)
        })
    }

    fn lines(&self, cx: &Context<Self>) -> Stateful<Div> {
        let current = self.current().map(|(index, _)| index);
        let session = self.session.read(cx);
        let lines = self.rows.iter().enumerate().map(|(index, row)| match row {
            Row::Head(name) => head_line(name, cx).into_any_element(),
            Row::Item(item) => {
                let target = item.target.clone();
                let key = match &item.target {
                    Target::Run(command) => self.keys.get(command.name),
                    _ => None,
                };
                let line = item_line(
                    index,
                    item,
                    key.cloned(),
                    session,
                    current == Some(index),
                    cx,
                );
                line.when(item.hindrance.is_none(), |line| {
                    line.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.follow(target.clone(), false, cx);
                        }))
                })
                .into_any_element()
            }
        });
        div()
            .id("command-lines")
            .px(dp(8.))
            .pb(dp(8.))
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .children(lines)
    }

    fn foot(&self, cx: &Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let found = self.found.as_ref()?;
        let session = self.session.read(cx);
        let reach = reach_words(&found.results, session);
        let servers = server_words(session, &self.text(cx));
        Some(
            div()
                .flex_none()
                .px(dp(18.))
                .py(dp(9.))
                .border_t_1()
                .border_color(palette.border)
                .type_note()
                .text_color(palette.muted)
                .child(reach)
                .children(servers.map(|words| {
                    let bar = asking_bar(session, &self.text(cx));
                    let bar = bar.map(|bar| div().flex_none().child(bar));
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(8.))
                        .child(div().min_w_0().child(words))
                        .children(bar)
                })),
        )
    }
}

impl Render for CommandField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let text = self.text(cx);
        let errors = self.errors.iter();
        let errors: Vec<_> = errors
            .filter_map(|error| self.error_line(error, &text, cx))
            .collect();
        let room = window.viewport_size().height - dp(TOP + 24.).to_pixels(window.rem_size());
        div()
            .key_context("Sheet CommandField")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(super::field::Finished::Left)))
            .on_action(cx.listener(|this, _: &NextLine, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousLine, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &RunLine, _, cx| this.choose(false, cx)))
            .on_action(cx.listener(|this, _: &SaveLine, _, cx| this.choose(true, cx)))
            .id("command-field")
            .relative()
            .children(tour::target(tour::Target::Field, cx))
            .role(gpui::Role::Dialog)
            .aria_label(t!("command.field").into_owned())
            .w(dp(WIDTH))
            .max_w_full()
            .max_h(room)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(12.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .child(self.input_line(cx))
            .children(errors)
            .children(self.chip_line(&text, cx))
            .children(self.notes(&text, cx))
            .child(
                // As high as the lines, or as the room that is left for them.
                self.smooth
                    .wrap_faded(self.lines(cx), palette.surface)
                    .h_auto()
                    .min_h_0()
                    .flex()
                    .flex_col(),
            )
            .children(self.foot(cx))
    }
}

/// The key that saves a file.
pub fn save_key() -> String {
    shortcut("S")
}
