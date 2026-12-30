//! The saved replies by name, for the letter on the screen (section 14.1).

use std::{ops::Range, rc::Rc};

use gpui::{App, Context, Entity, FocusHandle, Focusable, Window, div, prelude::*, uniform_list};
use letter_core::fold;
use letter_language::Language;
use letter_settings::SavedReply;
use rust_i18n::t;

use super::{
    Question,
    choice_row::ChoiceRow,
    host::Sheet,
    parts::{fault, foot, head},
};
use crate::{
    attention::sheet::{Accept, ChooseNext, ChoosePrevious},
    session::{Session, writing::SavedReplies},
    shared::{
        palette::Palette,
        ui::{Button, TextField, TextFieldEvent, TypeScale, dp},
    },
};

const ROW: f32 = 36.;
/// So many are in sight at once.
const SHOWN: usize = 8;

type Then = Rc<dyn Fn(&SavedReply, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct ReplyWanted {
    /// What becomes a new reply when the user wants to keep the letter.
    pub begun: SavedReply,
    pub then: Then,
}

pub struct ReplyPicker {
    session: Entity<Session>,
    focus: FocusHandle,
    field: Entity<TextField>,
    wanted: ReplyWanted,
    chosen: usize,
    scroll: gpui::UniformListScrollHandle,
}

impl ReplyPicker {
    pub fn new(
        session: Entity<Session>,
        wanted: ReplyWanted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        session.update(cx, Session::read_saved_replies);
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let field = cx.new(|cx| TextField::new("replies.find", cx));
        cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            TextFieldEvent::Changed => this.choose(0, cx),
            TextFieldEvent::Submitted => this.accept(window, cx),
        })
        .detach();
        Self {
            session,
            focus: cx.focus_handle(),
            field,
            wanted,
            chosen: 0,
            scroll: gpui::UniformListScrollHandle::new(),
        }
    }

    /// Those whose name or text has the typed words, by name first.
    fn found(&self, cx: &App) -> Vec<SavedReply> {
        let words = fold(self.field.read(cx).text().trim()).into_owned();
        let Some(replies) = self.session.read(cx).area::<SavedReplies>() else {
            return Vec::new();
        };
        let (mut named, mut others) = (Vec::new(), Vec::new());
        for reply in replies.list.iter() {
            if fold(&reply.name).contains(&words) {
                named.push(reply.clone());
            } else if fold(&reply.text).contains(&words) {
                others.push(reply.clone());
            }
        }
        named.append(&mut others);
        named
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.chosen = index;
        self.scroll
            .scroll_to_item(index, gpui::ScrollStrategy::Nearest);
        cx.notify();
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let last = self.found(cx).len().saturating_sub(1);
        let index = if forward {
            (self.chosen + 1).min(last)
        } else {
            self.chosen.saturating_sub(1)
        };
        self.choose(index, cx);
    }

    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reply) = self.found(cx).get(self.chosen) {
            self.session.update(cx, Session::end_question);
            (self.wanted.then)(reply, window, cx);
        }
    }

    /// Keeps what is written in the letter.
    fn keep_button(&self, cx: &Context<Self>) -> Button {
        let begun = self.wanted.begun.clone();
        Button::new("keep-reply", t!("replies.keep_this"))
            .disabled(begun.text.is_empty())
            .on_click(cx.listener(move |this, _, _, cx| {
                let edit = Question::EditReply(begun.clone(), None);
                this.session
                    .update(cx, |session, cx| session.put_question(edit, cx));
            }))
    }

    fn rows(&self, found: Vec<SavedReply>, cx: &Context<Self>) -> gpui::UniformList {
        let (chosen, this) = (self.chosen, cx.entity().downgrade());
        let here = Language::current().tag();
        let count = found.len();
        uniform_list("saved-replies", count, move |range: Range<usize>, _, _| {
            let rows = range.map(|index| {
                let (reply, this) = (&found[index], this.clone());
                let first = reply.text.lines().find(|line| !line.trim().is_empty());
                let first = first.unwrap_or_default().trim();
                let note = match reply.language.as_str() {
                    "" => first.to_owned(),
                    language if language == here => first.to_owned(),
                    language => format!("{first} · {language}"),
                };
                let accept = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    this.update(cx, |this, cx| {
                        this.chosen = index;
                        this.accept(window, cx);
                    })
                    .ok();
                };
                ChoiceRow::new(
                    ("reply", index),
                    reply.name.clone(),
                    index == chosen,
                    accept,
                )
                .note(Some(note))
            });
            rows.collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
    }
}

impl Sheet for ReplyPicker {
    const WIDTH: f32 = 640.;

    fn title(&self) -> String {
        t!("replies.title").into_owned()
    }

    fn frame_focus(&self) -> FocusHandle {
        self.focus.clone()
    }
}

impl Focusable for ReplyPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Render for ReplyPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let found = self.found(cx);
        let session = self.session.read(cx);
        let known = session.area::<SavedReplies>().filter(|it| it.is_read);
        let is_empty = known.is_some_and(|it| it.list.is_empty());
        let trouble = known.and_then(|it| it.fault.clone());
        let nothing = (known.is_some() && found.is_empty()).then(|| {
            let words = if is_empty {
                t!("replies.empty")
            } else {
                t!("replies.not_found")
            };
            let line = div().px(dp(12.)).py(dp(8.)).text_color(palette.muted);
            line.child(words.into_owned())
        });
        let height = found.len().clamp(1, SHOWN) as f32 * ROW;
        let insert = Button::new("insert-reply", t!("replies.insert_this"))
            .key("Enter")
            .primary()
            .disabled(found.is_empty())
            .on_click(cx.listener(|this, _, window, cx| this.accept(window, cx)));
        let rows = (!found.is_empty()).then(|| self.rows(found, cx).h(dp(height)));
        div()
            .track_focus(&self.focus)
            .key_context("ReplyPicker")
            .on_action(cx.listener(|this, _: &Accept, window, cx| {
                if this.focus.is_focused(window) {
                    this.accept(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &ChooseNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &ChoosePrevious, _, cx| this.step(false, cx)))
            .type_body()
            .child(head(self.title(), None::<String>, cx))
            .child(div().px(dp(24.)).pb(dp(8.)).child(self.field.clone()))
            .child(
                div()
                    .px(dp(12.))
                    .pb(dp(16.))
                    .children(rows)
                    .children(nothing)
                    .children(trouble.map(|text| fault(text, cx))),
            )
            .child(foot(&self.session, [self.keep_button(cx)], insert, cx))
    }
}
