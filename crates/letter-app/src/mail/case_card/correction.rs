//! Corrections of what Letter read: the date, the way of answering, and the
//! address of a panel, which only the user can give.

use chrono::{DateTime, Utc};
use gpui::{Context, Div, Entity, Focusable, Window, div, prelude::*};
use letter_attention::{AnswerWay, Ledger, Organisation};
use rust_i18n::t;

use super::{
    super::{Reader, dossier::CaseFile},
    facts::{Correction, answer_words},
    input::{read_address, read_date, written},
};
use crate::{
    app::triage::Command,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, TextField, TextFieldEvent, TypeScale, dp},
    },
};

/// What is being corrected.
pub enum Editing {
    Date(Entity<TextField>),
    AnswerWay,
    Panel(Entity<TextField>),
}

impl Reader {
    pub(super) fn case_file(&self) -> Option<&CaseFile> {
        self.dossier.as_ref()?.case.as_deref()
    }

    pub(super) fn correct(
        &mut self,
        correction: Correction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.card.editing = Some(match correction {
            Correction::AnswerWay => Editing::AnswerWay,
            Correction::Date => {
                let known = self.case_file().and_then(CaseFile::written_date);
                Editing::Date(Self::field(
                    &t!("card.date_format"),
                    known,
                    Self::save_date,
                    window,
                    cx,
                ))
            }
        });
        cx.notify();
    }

    pub(super) fn edit_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hint = t!("card.panel_hint");
        let known = self
            .case_file()
            .and_then(CaseFile::panel)
            .map(str::to_owned);
        let field = Self::field(&hint, known, Self::save_panel, window, cx);
        self.card.editing = Some(Editing::Panel(field));
        cx.notify();
    }

    fn field(
        hint: &str,
        text: Option<String>,
        save: fn(&mut Self, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextField> {
        let field = cx.new(|cx| TextField::new(hint.to_owned(), cx));
        if let Some(text) = text {
            field.update(cx, |field, cx| field.set_text(&text, cx));
        }
        cx.subscribe(&field, move |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted {
                save(this, cx);
            }
            cx.notify();
        })
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        field
    }

    pub(super) fn stop_editing(&mut self, cx: &mut Context<Self>) {
        self.card.editing = None;
        cx.notify();
    }

    pub(super) fn date_editor(
        &self,
        file: &CaseFile,
        field: &Entity<TextField>,
        cx: &Context<Self>,
    ) -> Div {
        let date = read_date(field.read(cx).text());
        // The field shows no seconds, so the words are compared.
        let is_known = date.is_some() && file.written_date() == date.map(written);
        let label = if is_known {
            t!("card.confirm")
        } else {
            t!("card.set_date")
        };
        let note = date.map_or_else(
            || t!("card.date_not_read").into_owned(),
            |date| DateLabel::new(date).exact(),
        );
        div()
            .child(field.clone())
            .child(muted(note, cx))
            .child(Self::choices(
                Button::new("save-date", label)
                    .small()
                    .primary()
                    .disabled(date.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.save_date(cx))),
                cx,
            ))
    }

    fn save_date(&mut self, cx: &mut Context<Self>) {
        let Some(Editing::Date(field)) = &self.card.editing else {
            return;
        };
        if let Some(date) = read_date(field.read(cx).text()) {
            self.set_date(date, cx);
        }
    }

    pub(super) fn set_date(&mut self, date: DateTime<Utc>, cx: &mut Context<Self>) {
        let Some(item) = self.case_file().map(CaseFile::item) else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.decide(item, Command::ChangeDate(date), cx);
        });
        self.stop_editing(cx);
    }

    pub(super) fn way_editor(file: &CaseFile, cx: &Context<Self>) -> Div {
        let who = &file.case.content.who;
        let ways = [AnswerWay::Mail, AnswerWay::Panel];
        let buttons = ways
            .into_iter()
            .zip(["way-mail", "way-panel"])
            .map(|(way, id)| {
                Button::new(id, answer_words(way))
                    .small()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change_organisation(cx, move |known| known.answer_way = way);
                    }))
            });
        // Where to open a panel is asked by its button until it is known.
        let address = file.panel().map(|_| {
            Button::new("way-address", t!("card.other_panel"))
                .small()
                .on_click(cx.listener(|this, _, window, cx| this.edit_panel(window, cx)))
        });
        div()
            .child(muted(t!("card.way_question", who = who).into_owned(), cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(dp(6.))
                    .children(buttons)
                    .children(address),
            )
    }

    pub(super) fn panel_editor(field: &Entity<TextField>, cx: &Context<Self>) -> Div {
        let address = read_address(field.read(cx).text());
        div()
            .child(field.clone())
            .child(muted(t!("card.panel_note").into_owned(), cx))
            .child(Self::choices(
                Button::new("save-address", t!("card.save"))
                    .small()
                    .primary()
                    .disabled(address.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.save_panel(cx))),
                cx,
            ))
    }

    fn save_panel(&mut self, cx: &mut Context<Self>) {
        let Some(Editing::Panel(field)) = &self.card.editing else {
            return;
        };
        if let Some(address) = read_address(field.read(cx).text()) {
            self.change_organisation(cx, move |known| known.panel = Some(address));
        }
    }

    fn choices(save: Button, cx: &Context<Self>) -> Div {
        div().flex().gap(dp(6.)).child(save).child(
            Button::new("stop-editing", t!("card.cancel"))
                .small()
                .on_click(cx.listener(|this, _, _, cx| this.stop_editing(cx))),
        )
    }

    /// Remembers something about the other side for all its mail.
    fn change_organisation(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Organisation),
    ) {
        self.stop_editing(cx);
        let Some(mut known) = self.case_file().and_then(CaseFile::organisation_or_new) else {
            return;
        };
        change(&mut known);
        let work = self.session.read(cx).services.work.clone();
        let saving = cx.background_spawn(async move { work.save_organisation(&known) });
        cx.spawn(async move |this, cx| {
            let result = saving.await;
            this.update(cx, |this, cx| {
                this.session.update(cx, |session, cx| match result {
                    Ok(()) => session.reload_board(cx),
                    Err(error) => {
                        session.report(error);
                        cx.notify();
                    }
                });
                this.read_dossier(cx);
            })
            .ok();
        })
        .detach();
    }
}

fn muted(text: String, cx: &gpui::App) -> Div {
    div()
        .type_note()
        .text_color(Palette::of(cx).muted)
        .child(text)
}
