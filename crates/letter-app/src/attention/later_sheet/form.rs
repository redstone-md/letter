//! How the sheet looks.

use gpui::{Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};
use rust_i18n::t;

use super::{
    super::{
        choices::Choice,
        sheet::{Accept, CONTEXT, ChooseNext, ChoosePrevious, Tick},
        sheet_frame::frame,
    },
    LaterSheet,
};
use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, IconName, Toggle, TypeScale, dp, icon},
    },
};

impl LaterSheet {
    fn row(&self, index: usize, choice: Choice, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let is_chosen = index == self.chosen;
        let label = match choice {
            Choice::Today(_) => t!("later.today"),
            Choice::Tomorrow(_) => t!("later.tomorrow"),
            Choice::WorkingDays(_) => t!("later.working_days"),
            Choice::Monday(_) => t!("later.monday"),
            Choice::BeforeDate(_) => t!("later.before"),
            Choice::Other => t!("later.other"),
        };
        let when = choice.at().map(|at| {
            let time = DateLabel::new(at).moment();
            if self.stated.is_some_and(|stated| at >= stated) {
                format!("{time}, {}", t!("later.after_date"))
            } else {
                time
            }
        });
        div()
            .id(("choice", index))
            .role(gpui::Role::RadioButton)
            .aria_label(label.clone().into_owned())
            .aria_selected(is_chosen)
            .h(dp(36.))
            .px(dp(12.))
            .flex()
            .items_center()
            .gap(dp(10.))
            .rounded(px(7.))
            .hover(|style| style.bg(palette.hover))
            .when(is_chosen, |row| {
                row.bg(palette.selected).font_weight(FontWeight::MEDIUM)
            })
            .on_click(cx.listener(move |this, _, window, cx| this.choose(index, window, cx)))
            .child(
                div()
                    .size(dp(16.))
                    .flex_none()
                    .children(is_chosen.then(|| icon(IconName::Check, dp(16.), palette.accent))),
            )
            .child(div().flex_1().child(label.into_owned()))
            .children(when.map(|when| {
                div()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(palette.muted)
                    .child(when)
            }))
    }

    fn answer_line(&self, cx: &Context<Self>) -> Div {
        let sheet = cx.entity();
        let toggle = Toggle::new(
            "until-answer",
            t!("later.answer"),
            self.until_answer,
            move |_, _, cx| sheet.update(cx, Self::tick),
        );
        div()
            .px(dp(12.))
            .h(dp(40.))
            .flex()
            .items_center()
            .gap(dp(10.))
            .child(div().flex_1().child(t!("later.answer").into_owned()))
            .child(toggle)
    }

    fn foot(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.clone();
        let action = if self.is_date {
            t!("later.set_date")
        } else {
            t!("later.put_away")
        };
        div()
            .px(dp(24.))
            .py(dp(14.))
            .flex()
            .items_center()
            .justify_end()
            .gap(dp(8.))
            .border_t_1()
            .border_color(palette.border)
            .rounded_b(px(12.))
            .bg(palette.raised)
            .child(
                Button::new("cancel", t!("action.cancel"))
                    .key("Esc")
                    .on_click(move |_, _, cx| session.update(cx, Session::stop_asking)),
            )
            .child(
                Button::new("accept", action)
                    .key("Enter")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.accept(cx))),
            )
    }

    fn head(&self, title: &SharedString, cx: &Context<Self>) -> Div {
        div()
            .px(dp(24.))
            .pt(dp(20.))
            .pb(dp(8.))
            .flex()
            .items_center()
            .gap(dp(24.))
            .child(div().flex_none().type_heading().child(title.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_color(Palette::of(cx).muted)
                    .child(self.title.clone()),
            )
    }
}

impl Render for LaterSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let title: SharedString = if self.is_date {
            t!("later.date_title").into_owned().into()
        } else {
            t!("later.title").into_owned().into()
        };
        let is_other = self.choices[self.chosen] == Choice::Other;
        let is_late = !self.is_date && self.choices.len() == 1;
        let note = |text: String| div().px(dp(12.)).pb(dp(8.)).child(text);
        let rows = self.choices.iter().enumerate();
        let rows = rows.map(|(index, choice)| self.row(index, *choice, cx));
        let body = div()
            .px(dp(12.))
            .pb(dp(16.))
            .flex()
            .flex_col()
            .children(self.stated.filter(|_| !self.is_date).map(|at| {
                let date = DateLabel::new(at).moment();
                note(t!("later.stated", date = date).into_owned()).text_color(palette.muted)
            }))
            .when(is_late, |body| {
                body.child(note(t!("later.late_case").into_owned()))
            })
            .when(!self.is_date, |body| body.children(rows))
            .when(is_other, |body| {
                body.child(div().p(dp(12.)).child(self.other.clone()))
            })
            .children(
                self.fault
                    .clone()
                    .map(|fault| note(fault).text_color(palette.signal)),
            )
            .when(!self.is_date, |body| {
                body.child(self.answer_line(cx))
                    .child(div().px(dp(12.)).pt(dp(4.)).child(self.note.clone()))
            });
        let sheet = div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Accept, window, cx| {
                // A button that has the focus is pressed instead.
                if this.focus.is_focused(window) {
                    this.accept(cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &ChooseNext, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &ChoosePrevious, window, cx| {
                this.step(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Tick, window, cx| {
                if this.focus.is_focused(window) {
                    this.tick(cx);
                } else {
                    cx.propagate();
                }
            }))
            .type_body()
            .child(self.head(&title, cx))
            .child(body)
            .child(self.foot(cx));
        let is_open = self.session.read(cx).attention.asking.is_some();
        frame(&self.session, title.to_string(), sheet, is_open, window, cx)
    }
}
