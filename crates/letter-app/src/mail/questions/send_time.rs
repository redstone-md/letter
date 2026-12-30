//! "When does it go out?" (section 14.1).

use std::rc::Rc;

use chrono::{DateTime, Utc};
use gpui::{App, Context, Entity, FocusHandle, Focusable, Window, div, prelude::*};
use letter_language::Language;
use letter_mail::{OutgoingId, SendPlan};
use rust_i18n::t;

use super::{
    choice_row::ChoiceRow,
    host::Sheet,
    parts::{fault, foot, head},
};
use crate::{
    attention::{
        choices::{Choice, choices},
        sheet::{Accept, ChooseNext, ChoosePrevious},
        times::read_time,
    },
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, TextField, TextFieldEvent, TypeScale, dp},
        zone::local_zone,
    },
};

type Then = Rc<dyn Fn(SendPlan, &mut App)>;

/// Whose time is chosen.
#[derive(Clone)]
pub enum WhenChosen {
    /// The letter is still in its editor.
    Send(Then),
    /// It waits in the outbox.
    Move(OutgoingId),
}

#[derive(Clone)]
pub struct Timing {
    /// Names a letter that is not on the screen.
    pub subject: Option<String>,
    /// The time that was chosen before.
    pub at: Option<DateTime<Utc>>,
    pub then: WhenChosen,
}

pub struct SendTimeSheet {
    session: Entity<Session>,
    focus: FocusHandle,
    timing: Timing,
    choices: Vec<Choice>,
    chosen: usize,
    other: Entity<TextField>,
    fault: Option<String>,
    /// It may have arrived already, and the user has read that.
    may_repeat: bool,
}

impl SendTimeSheet {
    pub fn new(session: Entity<Session>, timing: Timing, cx: &mut Context<Self>) -> Self {
        let choices = choices(Utc::now(), None);
        let chosen = match timing.at {
            Some(_) => choices.len() - 1,
            None => 0,
        };
        let known = timing.at.map(|at| DateLabel::new(at).numeric());
        let other =
            cx.new(|cx| TextField::new("later.example", cx).with_text(&known.unwrap_or_default()));
        cx.subscribe(&other, |this, _, event, cx| match event {
            TextFieldEvent::Submitted => this.accept(cx),
            TextFieldEvent::Changed => {
                this.fault = None;
                cx.notify();
            }
        })
        .detach();
        Self {
            session,
            focus: cx.focus_handle(),
            timing,
            choices,
            chosen,
            other,
            fault: None,
            may_repeat: false,
        }
    }

    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.fault = None;
        self.chosen = index;
        window.focus(&self.focus_handle(cx), cx);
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

    fn time(&self, cx: &App) -> Result<DateTime<Utc>, String> {
        let now = Utc::now();
        let typed = || {
            let text = self.other.read(cx).text();
            read_time(text, now, Language::current())
                .ok_or_else(|| t!("later.not_understood").into_owned())
        };
        let at = self.choices[self.chosen].at().map_or_else(typed, Ok)?;
        if at <= now {
            return Err(t!("later.past").into_owned());
        }
        Ok(at)
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let at = match self.time(cx) {
            Ok(at) => at,
            Err(fault) => {
                self.fault = Some(fault);
                return cx.notify();
            }
        };
        let plan = SendPlan {
            at,
            time_zone: local_zone(),
        };
        match self.timing.then.clone() {
            WhenChosen::Send(then) => {
                self.session.update(cx, Session::end_question);
                then(plan, cx);
            }
            WhenChosen::Move(id) => self.move_letter(id, plan, cx),
        }
    }

    fn move_letter(&self, id: OutgoingId, plan: SendPlan, cx: &mut Context<Self>) {
        let (this, may_repeat) = (cx.entity().downgrade(), self.may_repeat);
        self.session.update(cx, |session, cx| {
            session.plan_letter(id, plan, may_repeat, cx, move |is_doubted, cx| {
                this.update(cx, |this, cx| {
                    if is_doubted {
                        this.may_repeat = true;
                        this.fault = Some(t!("outbox.may_have_arrived").into_owned());
                        cx.notify();
                    } else {
                        this.session.update(cx, Session::end_question);
                    }
                })
                .ok();
            });
        });
    }

    /// For a letter that waits in the outbox: the other two ways out.
    fn ways_out(&self, cx: &Context<Self>) -> Vec<Button> {
        let WhenChosen::Move(id) = self.timing.then else {
            return Vec::new();
        };
        type Act = fn(&mut Session, OutgoingId, &mut Context<Session>);
        let ways: [(_, _, Act); 2] = [
            ("send-now", t!("outbox.send_now"), Session::send_now),
            ("to-draft", t!("outbox.back_to_draft"), Session::recall),
        ];
        let buttons = ways.map(|(name, label, act)| {
            Button::new(name, label).on_click(cx.listener(move |this, _, _, cx| {
                this.session.update(cx, |session, cx| {
                    session.end_question(cx);
                    act(session, id, cx);
                });
            }))
        });
        buttons.into()
    }

    fn accept_button(&self, cx: &Context<Self>) -> Button {
        let label = if self.may_repeat {
            t!("compose.send_anyway")
        } else {
            t!("outbox.plan")
        };
        let accept = Button::new("accept", label).key("Enter").primary();
        accept.on_click(cx.listener(|this, _, _, cx| this.accept(cx)))
    }
}

fn label_of(choice: Choice) -> String {
    match choice {
        Choice::Today(_) => t!("later.today"),
        Choice::Tomorrow(_) => t!("later.tomorrow"),
        Choice::WorkingDays(_) => t!("later.working_days"),
        Choice::Monday(_) => t!("later.monday"),
        Choice::BeforeDate(_) => t!("later.before"),
        Choice::Other => t!("later.other"),
    }
    .into_owned()
}

impl Sheet for SendTimeSheet {
    const WIDTH: f32 = 560.;

    fn title(&self) -> String {
        t!("outbox.when").into_owned()
    }

    fn frame_focus(&self) -> FocusHandle {
        self.focus.clone()
    }
}

impl Focusable for SendTimeSheet {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.choices[self.chosen] == Choice::Other {
            self.other.focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }
}

impl Render for SendTimeSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.choices.iter().copied().enumerate();
        let rows = rows.map(|(index, choice)| {
            let choose = cx.listener(move |this, _, window, cx| this.choose(index, window, cx));
            ChoiceRow::new(
                ("time", index),
                label_of(choice),
                index == self.chosen,
                choose,
            )
            .note(choice.at().map(|at| DateLabel::new(at).moment()))
        });
        let is_other = self.choices[self.chosen] == Choice::Other;
        div()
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
            .type_body()
            .child(head(self.title(), self.timing.subject.clone(), cx))
            .child(
                div()
                    .px(dp(12.))
                    .pb(dp(16.))
                    .flex()
                    .flex_col()
                    .children(rows)
                    .when(is_other, |body| {
                        body.child(div().p(dp(12.)).child(self.other.clone()))
                    })
                    .children(self.fault.clone().map(|text| fault(text, cx)))
                    .child(
                        div()
                            .px(dp(12.))
                            .pt(dp(8.))
                            .type_note()
                            .text_color(Palette::of(cx).muted)
                            .child(t!("outbox.when_running").into_owned()),
                    ),
            )
            .child(foot(
                &self.session,
                self.ways_out(cx),
                self.accept_button(cx),
                cx,
            ))
    }
}
