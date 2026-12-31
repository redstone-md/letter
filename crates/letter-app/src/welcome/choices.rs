//! What is chosen on the pages about old mail, alerts and the background. It
//! becomes a setting with the main button of its page, never before.

use chrono::{Local, NaiveDate};
use gpui::{Context, Entity, prelude::*};
use letter_settings::SetupStep;

use super::Welcome;
use crate::{
    app::presence::autostart::Autostart,
    session::{Session, StartChoice},
    settings::{day_words, parse_day},
    shared::ui::TextField,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Today,
    Day,
    Always,
}

pub struct Choices {
    pub from: From,
    pub day: Entity<TextField>,
    pub hides_content: bool,
    pub is_quiet: bool,
    pub keeps_watching: bool,
    pub starts_with_computer: bool,
    /// "Did you see and hear it?" stands beside the button.
    pub asks_about_alert: bool,
}

impl Choices {
    pub fn new(cx: &mut Context<Welcome>) -> Self {
        Self {
            from: From::Today,
            day: cx.new(|cx| TextField::new("first_look.setting_field", cx).labelled()),
            hides_content: true,
            is_quiet: true,
            keeps_watching: true,
            starts_with_computer: true,
            asks_about_alert: false,
        }
    }

    /// Shows what is in force to somebody who was here before, and what fits
    /// most people to everybody else.
    pub fn fill(&mut self, step: SetupStep, session: &Entity<Session>, cx: &mut Context<Welcome>) {
        let session = session.read(cx);
        let was_here = !session.accounts.is_empty() && session.first_look().is_none();
        let settings = &session.settings;
        let known = &settings.notifications;
        match step {
            SetupStep::Mail => {}
            SetupStep::Start => {
                let today = Local::now().date_naive();
                let start = &settings.start;
                let day = start.date.filter(|day| *day != today);
                self.from = match start.date {
                    Some(_) if day.is_some() => From::Day,
                    None if start.counts_all || was_here => From::Always,
                    _ => From::Today,
                };
                let words = day_words(day.or(Some(today)));
                self.day.update(cx, |field, cx| field.set_text(&words, cx));
            }
            SetupStep::Alerts => {
                self.hides_content = !was_here || known.hide_content;
                self.is_quiet = known.quiet_hours.enabled;
                self.asks_about_alert = false;
            }
            SetupStep::Watch => {
                self.keeps_watching = known.keep_watching.unwrap_or(true);
                self.starts_with_computer =
                    known.keep_watching.is_none() || session.presence.autostart == Autostart::On;
            }
        }
    }

    /// The typed day, if mail can count from it.
    pub fn typed_day(&self, cx: &gpui::App) -> Option<NaiveDate> {
        parse_day(self.day.read(cx).text(), Local::now().date_naive()).flatten()
    }

    fn start(&self, cx: &gpui::App) -> Option<StartChoice> {
        Some(match self.from {
            From::Today => StartChoice::Today,
            From::Day => StartChoice::Day(self.typed_day(cx)?),
            From::Always => StartChoice::Everything,
        })
    }

    pub fn is_complete(&self, cx: &gpui::App) -> bool {
        self.start(cx).is_some()
    }
}

impl Welcome {
    /// Writes the answer of the page and goes on.
    pub(super) fn answer(&mut self, step: SetupStep, cx: &mut Context<Self>) {
        let start = self.choices.start(cx);
        if step == SetupStep::Start && start.is_none() {
            return;
        }
        let choices = &self.choices;
        self.session.update(cx, |session, cx| {
            match step {
                SetupStep::Mail => {}
                SetupStep::Start => {
                    if let Some(start) = start {
                        session.choose_start(start, cx);
                    }
                }
                SetupStep::Alerts => session.change_settings(cx, |settings| {
                    settings.notifications.hide_content = choices.hides_content;
                    settings.notifications.quiet_hours.enabled = choices.is_quiet;
                }),
                SetupStep::Watch => {
                    session.set_keep_watching(choices.keeps_watching, cx);
                    if can_start_itself(session) {
                        let is_on = choices.keeps_watching && choices.starts_with_computer;
                        session.set_autostart(is_on, cx);
                    }
                }
            }
            session.leave_step(step, cx);
        });
    }

    /// Goes on and leaves the settings as they are.
    pub(super) fn skip(&mut self, cx: &mut Context<Self>) {
        if let Some(crate::session::Layer::Setup(step)) = self.layer(cx) {
            self.session
                .update(cx, |session, cx| session.leave_step(step, cx));
        }
    }
}

/// A portable Letter would start with another mailbox, and some desktops know
/// no such thing.
pub fn can_start_itself(session: &Session) -> bool {
    session.presence.wishes.is_some()
        && !matches!(
            session.presence.autostart,
            Autostart::Portable | Autostart::Failed
        )
}
