//! The sheet of an import, from reading the file to signing in.

use gpui::{Context, Div, div, list, prelude::*};
use letter_work::{ImportChoices, ImportPreview};
use rust_i18n::t;

use super::{
    preview::{Line, brings_anything},
    sheet::{DataSheet, Parts},
    words::fault_words,
};
use crate::{
    session::data::{ImportStage, Importing},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{IconName, Tick, TypeScale, dp, empty_state, waiting_state},
    },
};

/// Head, ticks, buttons and air around the sheet.
const AROUND: f32 = 280.;
const TALLEST: f32 = 520.;
const LOWEST: f32 = 160.;

impl DataSheet {
    pub(super) fn import(&self, import: &Importing, room: f32, cx: &Context<Self>) -> Parts {
        let title = t!("data.sheet.title", file = import.file).into_owned();
        let height = (room - AROUND).clamp(LOWEST, TALLEST);
        let words = |key: &str| t!(format!("data.sheet.{key}")).into_owned();
        let message =
            |symbol, text: String| div().h(dp(LOWEST)).child(empty_state(symbol, text, cx));
        let waiting = |key: &'static str| div().h(dp(LOWEST)).child(waiting_state(key, words(key)));
        let close = || div().child(self.cancel(words("close"), cx));
        let (body, foot) = match &import.stage {
            ImportStage::Reading => (
                waiting("reading"),
                div().child(self.cancel(words("cancel"), cx)),
            ),
            ImportStage::Asking(_, preview) => {
                let made_at = DateLabel::new(preview.made_at).full();
                let from = t!(
                    "data.sheet.from",
                    version = preview.written_by,
                    date = made_at
                );
                let (body, foot) = if brings_anything(preview) {
                    self.question(preview, import.choices, height, cx)
                } else {
                    (message(IconName::Check, words("nothing")), close())
                };
                return Parts {
                    title,
                    aside: Some(from.into_owned()),
                    body,
                    foot,
                };
            }
            ImportStage::Applying => (waiting("applying"), div()),
            ImportStage::Done(accounts) if accounts.is_empty() => {
                (message(IconName::Check, words("done")), close())
            }
            ImportStage::Done(accounts) => {
                let names = accounts.iter().map(|account| account.address.clone());
                let names = names.map(|name| div().truncate().child(name));
                let body = div()
                    .id("imported-accounts")
                    .max_h(dp(height))
                    .overflow_y_scroll()
                    .p(dp(24.))
                    .flex()
                    .flex_col()
                    .gap(dp(8.))
                    .child(words("done"))
                    .child(words("done_sign_in"))
                    .children(names);
                let sign_in = self.answer(words("sign_in"), cx);
                (div().child(body), close().child(sign_in))
            }
            ImportStage::Failed(fault) => (message(IconName::Alert, fault_words(fault)), close()),
        };
        Parts {
            title,
            aside: None,
            body,
            foot,
        }
    }

    /// Near enough: a list has no height of its own, and a sheet of two lines
    /// shall not fill the window. What takes more room is scrolled to.
    fn lines_height(&self) -> f32 {
        let height = |line: &Line| match line {
            Line::Head(_) => 42.,
            Line::Fact(_) => 30.,
            // Often two lines long.
            Line::Access(text) => 30. * text.chars().count().div_ceil(75) as f32,
            Line::Entry(_, details) => 30. + 20. * details.len() as f32,
        };
        16. + self.lines.iter().map(height).sum::<f32>()
    }

    fn question(
        &self,
        preview: &ImportPreview,
        choices: ImportChoices,
        height: f32,
        cx: &Context<Self>,
    ) -> (Div, Div) {
        let palette = Palette::of(cx);
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _, cx| match this.lines.get(index) {
                Some(line) => row(line, cx).into_any_element(),
                None => div().into_any_element(),
            }),
        )
        .size_full();
        let settings = preview.changes_settings.then(|| {
            self.tick("import-settings", "settings", choices.settings, cx, |it| {
                &mut it.settings
            })
        });
        // Never ticked for the user: it lets others read mail.
        let access = (!preview.access.is_empty()).then(|| {
            self.tick("import-access", "access", choices.access, cx, |it| {
                &mut it.access
            })
        });
        let has_ticks = settings.is_some() || access.is_some();
        let ticks = div()
            .px(dp(24.))
            .py(dp(8.))
            .flex_none()
            .border_t_1()
            .border_color(palette.border)
            .children(settings)
            .children(access);
        let body = div()
            .child(
                div()
                    .h(dp(self.lines_height().min(height)))
                    .child(self.smooth.wrap_faded(rows, palette.surface)),
            )
            .when(has_ticks, |this| this.child(ticks));
        let foot = div()
            .child(
                div()
                    .flex_1()
                    .text_color(palette.muted)
                    .child(t!("data.sheet.server").into_owned()),
            )
            .child(self.cancel(t!("data.sheet.cancel").into_owned(), cx))
            .child(self.answer(t!("data.sheet.accept").into_owned(), cx));
        (body, foot)
    }

    fn tick(
        &self,
        id: &'static str,
        words: &str,
        is_on: bool,
        cx: &Context<Self>,
        field: fn(&mut ImportChoices) -> &mut bool,
    ) -> Div {
        let label = t!(format!("data.sheet.{words}")).into_owned();
        let turn = move |this: &mut Self, cx: &mut Context<Self>| {
            this.session.update(cx, |session, cx| {
                session.choose_for_import(cx, |choices| {
                    let choice = field(choices);
                    *choice = !*choice;
                });
            });
        };
        let tick = Tick::new(
            id,
            label.clone(),
            is_on,
            cx.listener(move |this, _: &bool, _, cx| turn(this, cx)),
        );
        div()
            .min_h(dp(32.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .child(tick)
            .child(
                div()
                    .id(words.to_owned())
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| turn(this, cx)))
                    .child(label),
            )
    }
}

fn row(line: &Line, cx: &Context<DataSheet>) -> Div {
    let palette = Palette::of(cx);
    let row = div().px(dp(24.)).py(dp(4.));
    match line {
        Line::Head(text) => row
            .pt(dp(16.))
            .text_color(palette.muted)
            .child(text.clone()),
        Line::Fact(text) => row.child(text.clone()),
        Line::Access(text) => row.child(text.clone()),
        Line::Entry(title, details) => {
            row.child(title.clone())
                .children(details.iter().map(|text| {
                    div()
                        .type_note()
                        .text_color(palette.muted)
                        .child(text.clone())
                }))
        }
    }
}
