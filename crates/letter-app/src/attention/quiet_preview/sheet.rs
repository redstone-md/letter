//! The preview as a sheet: its questions, its keys and what it waits for.

use std::collections::HashMap;

use gpui::{
    App, Context, Div, Entity, FocusHandle, KeyBinding, ScrollHandle, Task,
    UniformListScrollHandle, Window, actions, div, prelude::*, px,
};
use letter_attention::Target;

use super::{
    choice::{Choice, Line},
    state::{About, QuietState},
};
use crate::{
    app::triage::{Agreement, Glance, Rehearsal},
    attention::{
        sheet::{Accept, ChooseNext, ChoosePrevious, Tick, TickBack},
        sheet_frame::dialog_of,
        unclear_text::Excerpt,
    },
    session::Session,
    shared::{
        errors::describe,
        motion::Presence,
        palette::Palette,
        ui::{SmoothScroll, TypeScale, dp},
    },
    workspace::Dismiss,
};

const WIDTH: f32 = 960.;
/// One newsletter has one line, and little to say on the right.
const SMALL: (f32, f32) = (720., 340.);
const BODY: f32 = 440.;
const TALLEST: f32 = 760.;
/// Head, foot and air around the sheet.
const AROUND: f32 = 220.;
const KEY_CONTEXT: &str = "Sheet QuietSheet";
actions!(quiet_sheet, [OpenMail, CloseMail]);

pub(super) fn bind(cx: &mut App) {
    let sheet = Some("QuietSheet");
    cx.bind_keys([
        KeyBinding::new("right", OpenMail, sheet),
        KeyBinding::new("left", CloseMail, sheet),
    ]);
}

/// What the sheet has to show.
pub(super) enum Stage {
    /// With how much there is, as soon as that is known.
    Reading(Option<Glance>),
    Failed(String),
    /// The mail is not here any more.
    Gone,
    /// The user agreed before.
    Agreed(Agreement),
    Choosing(Box<Choice>),
}

/// The text of one of the mails, in place of the list.
pub(super) struct Opened {
    pub index: usize,
    pub excerpt: Option<Excerpt>,
}

pub struct QuietSheet {
    pub(super) session: Entity<Session>,
    pub(super) focus: FocusHandle,
    home: FocusHandle,
    presence: Presence,
    pub(super) about: Option<About>,
    pub(super) stage: Stage,
    pub(super) line: Option<Line>,
    pub(super) opened: Option<Opened>,
    /// Lines that were ticked, for Ctrl+Z.
    pub(super) ticked: Vec<Line>,
    /// The rules look at the mail again after a sentence was changed.
    pub(super) trying: HashMap<usize, Task<()>>,
    reading: Option<Task<()>>,
    /// Counts previews, so that the figure plays once for each.
    pub(super) shown: usize,
    pub(super) mails_scroll: UniformListScrollHandle,
    pub(super) mails_smooth: SmoothScroll,
    pub(super) lines_scroll: ScrollHandle,
    pub(super) lines_smooth: SmoothScroll,
}

impl QuietSheet {
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let (mails, lines) = (UniformListScrollHandle::new(), ScrollHandle::new());
        Self {
            session,
            focus: cx.focus_handle(),
            home,
            presence: Presence::default(),
            about: None,
            stage: Stage::Reading(None),
            line: None,
            opened: None,
            ticked: Vec::new(),
            trying: HashMap::new(),
            reading: None,
            shown: 0,
            mails_smooth: SmoothScroll::uniform(&mails),
            mails_scroll: mails,
            lines_smooth: SmoothScroll::new(&lines),
            lines_scroll: lines,
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let about = session.read(cx).area::<QuietState>();
        let about = about.and_then(|state| state.asking);
        if about == self.about {
            return;
        }
        self.about = about;
        self.presence
            .set(about.is_some(), |this: &mut Self| &mut this.presence, cx);
        if let Some(about) = about {
            self.read(about, cx);
            window.focus(&self.focus, cx);
            let focus = self.focus.clone();
            session.update(cx, |session, _| session.held_focus = Some(focus));
        } else {
            (self.reading, self.trying) = (None, HashMap::new());
            session.update(cx, |session, _| session.held_focus = None);
            if self.focus.contains_focused(window, cx) {
                window.focus(&self.home, cx);
            }
        }
        cx.notify();
    }

    fn read(&mut self, about: About, cx: &mut Context<Self>) {
        (self.stage, self.line, self.opened) = (Stage::Reading(None), None, None);
        self.trying.clear();
        self.ticked.clear();
        self.shown += 1;
        let desk = self.session.read(cx).services.desk.clone();
        let glancing = {
            let desk = desk.clone();
            let id = about.message();
            cx.background_spawn(async move { desk.rehearser.glance(id) })
        };
        let reading = cx.background_spawn(async move {
            let (known, rehearse): (_, Option<Rehearsal>) = match about {
                About::MailLike(id) => match desk.decisions.agreement_of(id)? {
                    Some(known) if known.trial_until.is_none() => (Some(known), None),
                    _ => (None, desk.rehearser.rehearse(id)?),
                },
                About::EveryNewsletter => {
                    let every = Target::every_newsletter();
                    match desk.decisions.agreement_about(every)? {
                        Some(known) => (Some(known), None),
                        None => (None, Some(desk.rehearser.rehearse_every_newsletter()?)),
                    }
                }
            };
            anyhow::Ok(match (known, rehearse) {
                (Some(agreement), _) => Stage::Agreed(agreement),
                (None, Some(rehearsal)) => {
                    Stage::Choosing(Box::new(Choice::new(rehearsal, about.message())))
                }
                (None, None) => Stage::Gone,
            })
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            // The preview itself says what went wrong.
            if let Ok(glance) = glancing.await {
                this.update(cx, |this, cx| {
                    this.stage = Stage::Reading(glance);
                    cx.notify();
                })
                .ok();
            }
            let stage = reading.await;
            this.update(cx, |this, cx| {
                this.stage = stage.unwrap_or_else(|error| {
                    tracing::warn!(%error, "a preview cannot be made");
                    Stage::Failed(describe(&error))
                });
                if let Stage::Choosing(choice) = &this.stage {
                    this.line = choice.lines().first().copied();
                }
                this.reading = None;
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn close(&self, cx: &mut Context<Self>) {
        self.session.update(cx, Session::stop_asking_quiet);
    }

    fn is_one_newsletter(&self) -> bool {
        match &self.stage {
            Stage::Reading(Some(glance)) => {
                glance.is_newsletter && self.about != Some(About::EveryNewsletter)
            }
            Stage::Choosing(choice) => !choice.has_ticks() && choice.rehearsal.texts.len() == 1,
            _ => false,
        }
    }

    fn content(&self, height: f32, is_narrow: bool, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let body = match &self.stage {
            Stage::Choosing(choice) => div()
                .flex()
                .size_full()
                .child(self.pack_side(choice, is_narrow, cx))
                .child(self.line_side(choice, cx)),
            Stage::Reading(Some(glance)) => self.glance(glance, is_narrow, cx),
            _ => self.message(cx),
        };
        div()
            .flex()
            .flex_col()
            .type_body()
            .child(self.head(cx))
            .child(
                div()
                    .h(dp(height))
                    .min_h_0()
                    .border_y_1()
                    .border_color(palette.border)
                    .child(body),
            )
            .child(self.foot(cx))
    }
}

impl Render for QuietSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.presence.is_mounted() {
            return div();
        }
        let is_narrow = window.viewport_size().width < px(1200.);
        let room = window.viewport_size().height / window.rem_size() * 16.;
        let height = (room - AROUND).clamp(BODY, TALLEST);
        let is_small = self.is_one_newsletter();
        let (width, height) = if is_small { SMALL } else { (WIDTH, height) };
        let sheet = self.content(height, is_narrow || is_small, cx);
        let session = self.session.clone();
        let close =
            move |_: &mut Window, cx: &mut App| session.update(cx, Session::stop_asking_quiet);
        let is_open = self.presence.is_open();
        let title = self.title();
        div()
            .absolute()
            .inset_0()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Accept, window, cx| this.accept(window, cx)))
            .on_action(cx.listener(|this, _: &ChooseNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &ChoosePrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &TickBack, _, cx| this.tick_back(cx)))
            .on_action(cx.listener(|this, _: &Tick, window, cx| {
                if !this.focus.is_focused(window) {
                    return cx.propagate();
                }
                if let Some(line) = this.line {
                    this.tick(line, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenMail, _, cx| this.open_next(cx)))
            .on_action(cx.listener(|this, _: &CloseMail, _, cx| {
                this.opened = None;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.go_back(cx)))
            .child(dialog_of(
                width,
                (title, sheet),
                is_open,
                &self.session,
                close,
                window,
                cx,
            ))
    }
}
