//! What keys and buttons do in the preview.

use std::sync::Arc;

use chrono::{TimeDelta, Utc};
use gpui::{AppContext, Context, ScrollStrategy, Window};
use letter_attention::Target;
use rust_i18n::t;

use super::{
    choice::Line,
    sheet::{Opened, QuietSheet, Stage},
};
use crate::{
    app::triage::{Consent, RehearsedMail},
    attention::unclear_text::read_excerpt,
    shared::{dates::DateLabel, errors::describe},
};

/// "Only try it".
const TRIAL: TimeDelta = TimeDelta::days(7);

impl QuietSheet {
    /// Escape: the mail that is open first, then the sheet.
    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.opened.take().is_none() {
            self.close(cx);
        }
        cx.notify();
    }

    pub(super) fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Stage::Choosing(choice) = &self.stage else {
            return;
        };
        let lines = choice.lines();
        let at = lines.iter().position(|line| Some(*line) == self.line);
        let next = match (at, forward) {
            (None, _) => 0,
            (Some(at), true) => (at + 1).min(lines.len().saturating_sub(1)),
            (Some(at), false) => at.saturating_sub(1),
        };
        if let Some(line) = lines.get(next) {
            self.look_at(*line, cx);
            self.scroll_to_line(next);
        }
    }

    pub(super) fn look_at(&mut self, line: Line, cx: &mut Context<Self>) {
        if let Stage::Choosing(choice) = &mut self.stage {
            choice.look_at(line);
            if self.line != Some(line) {
                self.mails_scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
            (self.line, self.opened) = (Some(line), None);
            cx.notify();
        }
    }

    /// Space, or a click on the box.
    pub(super) fn tick(&mut self, line: Line, cx: &mut Context<Self>) {
        self.ticked.push(line);
        self.turn(line, cx);
    }

    /// Ctrl+Z takes back the last tick, and never an act behind the sheet.
    pub(super) fn tick_back(&mut self, cx: &mut Context<Self>) {
        if let Some(line) = self.ticked.pop() {
            self.turn(line, cx);
        }
    }

    fn turn(&mut self, line: Line, cx: &mut Context<Self>) {
        self.look_at(line, cx);
        let Stage::Choosing(choice) = &mut self.stage else {
            return;
        };
        match line {
            Line::Text(index) => {
                choice.toggle(index);
            }
            Line::Sentence(index, hash) => {
                if let Some(text) = choice.require(index, hash) {
                    let desk = self.session.read(cx).services.desk.clone();
                    let rehearsal = choice.rehearsal.clone();
                    let trying = cx.background_spawn(async move {
                        desk.rehearser.try_again(&rehearsal, index, text)
                    });
                    // One for each text: a second sentence of another text must
                    // not leave this one counted by its old bounds.
                    let task = cx.spawn(async move |this, cx| {
                        let tried = trying.await;
                        this.update(cx, |this, cx| {
                            this.trying.remove(&index);
                            match (tried, &mut this.stage) {
                                (Ok(tried), Stage::Choosing(choice)) => choice.tried(index, tried),
                                (Err(error), _) => {
                                    this.stage = Stage::Failed(describe(&error.into()))
                                }
                                _ => {}
                            }
                            cx.notify();
                        })
                        .ok();
                    });
                    self.trying.insert(index, task);
                }
            }
            Line::Kept(_) => {}
        }
        cx.notify();
    }

    /// The mails of the line that is looked at.
    pub(super) fn mails(&self) -> Arc<Vec<RehearsedMail>> {
        match (&self.stage, self.line) {
            (Stage::Choosing(choice), Some(line)) => choice.mails_of(line),
            _ => Arc::default(),
        }
    }

    pub(super) fn open_next(&mut self, cx: &mut Context<Self>) {
        let next = self.opened.as_ref().map_or(0, |opened| opened.index + 1);
        self.open_mail(next, cx);
    }

    pub(super) fn open_mail(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.mails().get(index).map(|mail| mail.id) else {
            return;
        };
        self.opened = Some(Opened {
            index,
            excerpt: None,
        });
        let store = self.session.read(cx).services.store.clone();
        let reading = cx.background_spawn(async move { read_excerpt(&store, id, &[]) });
        cx.spawn(async move |this, cx| {
            let excerpt = reading.await;
            this.update(cx, |this, cx| {
                if let Some(opened) = this.opened.as_mut().filter(|it| it.index == index) {
                    opened.excerpt = Some(excerpt);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Enter. A button that has the focus is pressed instead: nobody agrees by
    /// pressing "Cancel".
    pub(super) fn accept(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return cx.propagate();
        }
        self.agree(false, cx);
    }

    pub(super) fn can_agree(&self) -> bool {
        let is_known = self.trying.is_empty();
        matches!(&self.stage, Stage::Choosing(choice) if is_known && !choice.is_empty())
    }

    pub(super) fn agree(&mut self, is_trial: bool, cx: &mut Context<Self>) {
        // A second click while the sheet fades would agree twice, and Undo takes
        // back one.
        if self.about.is_none() {
            return;
        }
        let Stage::Choosing(choice) = &self.stage else {
            return self.close(cx);
        };
        if !self.can_agree() {
            return;
        }
        let consent = choice.consent();
        let until = is_trial.then(|| Utc::now() + TRIAL);
        let words = match (&consent, until) {
            (_, Some(until)) => {
                let date = DateLabel::new(until).day();
                t!("quiet.bar.trial", date = date).into_owned()
            }
            (Consent::Newsletter(target), None) if *target == Target::every_newsletter() => {
                t!("quiet.bar.every_newsletter").into_owned()
            }
            (Consent::Newsletter(_), None) => {
                t!("quiet.bar.newsletter", who = choice.rehearsal.who).into_owned()
            }
            // It reaches older mail than the preview counts, so no number here.
            (Consent::Texts(..), None) => {
                t!("quiet.bar.agreed", who = choice.rehearsal.who).into_owned()
            }
        };
        let undone = t!("quiet.bar.no_longer", who = choice.rehearsal.who).into_owned();
        self.session.update(cx, |session, cx| {
            session.stop_asking_quiet(cx);
            session.agree_to_quiet(consent, until, words, undone, cx);
        });
    }
}
