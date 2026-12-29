//! One line of the right side: a text, a sentence that must stand in it, or
//! mails that stay in sight.

use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, relative,
};
use letter_attention::{Hindrance, ProposedSentence};
use rust_i18n::t;

use super::{
    choice::{Choice, KeptMails, Line},
    sheet::{QuietSheet, Stage},
    words::why_words,
};
use crate::{
    app::triage::{RehearsedText, Role, Why},
    shared::{
        palette::Palette,
        plural::{grouped, plural},
        ui::{IconName, Tick, TypeScale, dp, icon},
    },
};

impl QuietSheet {
    fn row(&self, line: Line, id: SharedString, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        // A single line is no choice.
        let is_choice = matches!(&self.stage, Stage::Choosing(it) if it.lines().len() > 1);
        let is_current = is_choice && self.line == Some(line);
        div()
            .id(id)
            .role(gpui::Role::ListItem)
            .aria_selected(is_current)
            .relative()
            .flex_none()
            .w_full()
            .px(dp(24.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .when(is_current, |row| row.bg(palette.selected))
            .when(!is_current, |row| {
                row.hover(|style| style.bg(palette.hover))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.look_at(line, cx)))
    }

    pub(super) fn text_row(
        &self,
        choice: &Choice,
        index: usize,
        text: &RehearsedText,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let line = Line::Text(index);
        let is_ticked = choice.is_ticked(index);
        let box_or_mark = if !choice.has_ticks() {
            None
        } else if text.can_be_ticked() {
            Some(
                Tick::new(
                    ("quiet-text", index),
                    text.label.clone(),
                    is_ticked,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tick(line, cx);
                    }),
                )
                .of_row()
                .into_any_element(),
            )
        } else {
            let mark = icon(IconName::Eye, dp(16.), palette.muted);
            Some(mark.into_any_element())
        };
        let (all, quiet) = (text.mails.len() as u64, text.quiet() as u64);
        let note = match choice.taken_along(index) {
            0 => text_note(text),
            along => Some(plural("quiet.along", along as u64)),
        };
        self.row(line, format!("text {index}").into(), cx)
            .min_h(dp(40.))
            .border_b_1()
            .border_color(palette.border)
            .children(box_or_mark)
            .child(
                div()
                    .w(dp(if choice.has_parts() { 68. } else { 48. }))
                    .flex_none()
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if quiet < all && is_ticked {
                        t!("quiet.of", some = grouped(quiet), all = grouped(all)).into_owned()
                    } else {
                        grouped(all)
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(text.label.clone()),
            )
            .children(note.map(|note| {
                div()
                    .flex_none()
                    .max_w(relative(0.45))
                    .py(dp(4.))
                    .text_right()
                    .text_color(palette.muted)
                    .child(note)
            }))
            .into_any_element()
    }

    pub(super) fn sentence_row(
        &self,
        choice: &Choice,
        index: usize,
        sentence: &ProposedSentence,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let line = Line::Sentence(index, sentence.hash);
        let all = choice.rehearsal.texts[index].mails.len();
        let note = if sentence.missing_in > 0 {
            let missing = grouped(sentence.missing_in.into());
            let words = t!(
                "quiet.missing_in",
                some = missing,
                all = grouped(all as u64)
            );
            Some(words.into_owned())
        } else {
            (!sentence.is_required).then(|| t!("quiet.may_be_missing").into_owned())
        };
        self.row(line, format!("sentence {}", sentence.hash).into(), cx)
            .min_h(dp(32.))
            .py(dp(4.))
            .child(
                Tick::new(
                    SharedString::from(format!("tick {}", sentence.hash)),
                    sentence.words.clone(),
                    sentence.is_required,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tick(line, cx);
                    }),
                )
                .of_row(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_clamp(2)
                    .child(t!("reason.quote", words = sentence.words).into_owned()),
            )
            .children(note.map(|note| {
                div()
                    .flex_none()
                    .type_note()
                    .text_color(palette.muted)
                    .child(note)
            }))
            .into_any_element()
    }

    pub(super) fn kept_row(&self, kept: &KeptMails, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let line = Line::Kept(kept.kept);
        let what = match &kept.mails[..] {
            [mail] if !mail.subject.trim().is_empty() => {
                t!("reason.quote", words = mail.subject).into_owned()
            }
            mails => plural("list.of_mail", mails.len() as u64),
        };
        self.row(line, format!("kept {:?}", kept.kept).into(), cx)
            .min_h(dp(32.))
            .py(dp(4.))
            .child(sun_mark(palette))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .gap_x(dp(8.))
                    .child(div().max_w_full().truncate().child(what))
                    .child(
                        div()
                            .text_color(palette.muted)
                            .child(kept.kept.words(kept.mails.len())),
                    ),
            )
            .into_any_element()
    }
}

/// The yellow edge of what stays with the user.
pub(super) fn sun_mark(palette: Palette) -> Div {
    div()
        .w(px(6.))
        .h(dp(18.))
        .flex_none()
        .bg(palette.sun)
        .border_1()
        .border_color(palette.sun_edge)
}

fn text_note(text: &RehearsedText) -> Option<String> {
    match (text.hindrance(), text.role) {
        (Some(Hindrance::SeenRarely), _) => {
            Some(plural("quiet.seen_only", text.mails.len() as u64))
        }
        (Some(hindrance), _) => Some(why_words(Why::Hindrance(hindrance), text.mails.len())),
        (None, Some(Role::Start)) => Some(t!("quiet.start").into_owned()),
        (None, Some(Role::End)) => Some(t!("quiet.end").into_owned()),
        (None, None) => None,
    }
}
