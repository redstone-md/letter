//! "Until when?", and "which date is right?" (section 7.10).

mod form;

use chrono::{DateTime, Local, Utc};
use gpui::{App, Context, Entity, FocusHandle, Focusable, Window, prelude::*};
use letter_attention::ReturnItem;
use rust_i18n::t;

use super::{
    choices::{Choice, choices},
    times::read_time,
    waited_for::is_mine_last,
    why::title_of,
};
use crate::{
    app::triage::{Command, Wait},
    session::{Session, attention_state::Asking},
    shared::{
        dates::DateLabel,
        plural::plural,
        ui::{TextField, TextFieldEvent},
    },
};

pub struct LaterSheet {
    session: Entity<Session>,
    /// Of the whole sheet.
    pub(super) focus: FocusHandle,
    title: String,
    /// Asks which date of the case is right, and not when it comes back.
    is_date: bool,
    due: Option<DateTime<Utc>>,
    /// The date that the case or the mail names. Of a mail it is no limit,
    /// because nobody confirmed it.
    stated: Option<DateTime<Utc>>,
    choices: Vec<Choice>,
    chosen: usize,
    until_answer: bool,
    /// The preset must not undo what the user chose meanwhile.
    is_touched: bool,
    other: Entity<TextField>,
    note: Entity<TextField>,
    fault: Option<String>,
}

impl LaterSheet {
    pub fn new(session: Entity<Session>, asking: &Asking, cx: &mut Context<Self>) -> Self {
        let is_date = matches!(asking, Asking::WhichDate(_));
        let item = asking.item();
        let state = session.read(cx);
        // Several come back at once, so before the first of their dates.
        let items = match asking {
            Asking::UntilWhenAll(ticked) => ticked.iter().map(|(item, _)| item).collect(),
            _ => vec![item],
        };
        let cases = items.into_iter().filter_map(|item| state.open_case(item));
        let due = cases.filter_map(|case| case.due.at()).min();
        let unclear = match item {
            ReturnItem::Mail(key) => state.attention.unclear_row(key),
            ReturnItem::Case(_) => None,
        };
        let stated = due.or_else(|| unclear.and_then(|row| row.due));
        let title = match asking {
            Asking::UntilWhenAll(ticked) => {
                let count = ticked.iter().map(|(_, ids)| ids.len()).sum::<usize>();
                plural("list.of_mail", count as u64)
            }
            _ => title_of(state, item),
        };
        let choices = if is_date {
            vec![Choice::Other]
        } else {
            choices(Utc::now(), due)
        };
        let other = cx.new(|cx| {
            let field = TextField::new(t!("later.example"), cx);
            let known = due.filter(|_| is_date).map(|due| {
                let due = due.with_timezone(&Local);
                due.format("%d.%m.%Y %H:%M").to_string()
            });
            field.with_text(&known.unwrap_or_default())
        });
        let note = cx.new(|cx| TextField::new(t!("later.note"), cx));
        for field in [&other, &note] {
            cx.subscribe(field, |this, _, event, cx| match event {
                TextFieldEvent::Submitted => this.accept(cx),
                TextFieldEvent::Changed => {
                    this.fault = None;
                    cx.notify();
                }
            })
            .detach();
        }
        let sheet = Self {
            focus: cx.focus_handle(),
            title,
            is_date,
            due,
            stated,
            choices,
            chosen: 0,
            until_answer: false,
            is_touched: is_date,
            other,
            note,
            fault: None,
            session,
        };
        sheet.preset_answer(item, cx);
        sheet
    }

    /// Who wrote last waits for an answer.
    fn preset_answer(&self, item: &ReturnItem, cx: &Context<Self>) {
        let session = self.session.read(cx);
        let Some(id) = session.message_of(item).or(session.current_message()) else {
            return;
        };
        let store = session.services.store.clone();
        let reading = cx.background_spawn(async move { is_mine_last(&store, id) });
        cx.spawn(async move |this, cx| {
            let is_mine = reading.await;
            this.update(cx, |sheet, cx| {
                if is_mine && !sheet.is_touched {
                    sheet.until_answer = true;
                    let is_patient = |choice: &Choice| matches!(choice, Choice::WorkingDays(_));
                    let patient = sheet.choices.iter().position(is_patient);
                    sheet.chosen = patient.unwrap_or_default();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.is_touched = true;
        self.fault = None;
        self.chosen = index;
        let is_other = self.choices.get(index) == Some(&Choice::Other);
        let focus = if is_other {
            self.other.focus_handle(cx)
        } else {
            self.focus.clone()
        };
        window.focus(&focus, cx);
        cx.notify();
    }

    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.choices.len() - 1;
        let index = if forward {
            (self.chosen + 1).min(last)
        } else {
            self.chosen.saturating_sub(1)
        };
        self.choose(index, window, cx);
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        self.is_touched = true;
        self.until_answer = !self.until_answer;
        cx.notify();
    }

    fn time(&self, cx: &App) -> Result<DateTime<Utc>, String> {
        let now = Utc::now();
        let typed = || {
            let text = self.other.read(cx).text();
            read_time(text, now).ok_or_else(|| t!("later.not_understood").into_owned())
        };
        let at = self.choices[self.chosen].at().map_or_else(typed, Ok)?;
        if at <= now {
            return Err(t!("later.past").into_owned());
        }
        match self.due.filter(|due| !self.is_date && at >= *due) {
            Some(due) => {
                let date = DateLabel::new(due).return_words();
                Err(t!("later.too_late", date = date).into_owned())
            }
            None => Ok(at),
        }
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let at = match self.time(cx) {
            Ok(at) => at,
            Err(fault) => {
                self.fault = Some(fault);
                return cx.notify();
            }
        };
        let command = if self.is_date {
            Command::ChangeDate(at)
        } else {
            Command::Later(Wait {
                until: at,
                until_answer: self.until_answer,
                note: self.note.read(cx).text().trim().to_owned(),
            })
        };
        self.session
            .update(cx, |session, cx| session.answer_asking(command, cx));
    }
}

impl Focusable for LaterSheet {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.choices[self.chosen] == Choice::Other {
            self.other.focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }
}
