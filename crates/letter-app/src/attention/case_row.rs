//! A case on one line (section 6.2): time left, who, what and why, how to
//! answer, account.

use chrono::{DateTime, Utc};
use gpui::{
    AnyElement, App, ClickEvent, Div, Entity, FontWeight, SharedString, Window, div, prelude::*,
};
use letter_attention::{AnswerWay, ReturnItem};
use letter_settings::Density;
use rust_i18n::t;

use super::{
    action_bar::Decision,
    links::TextLink,
    reasons::case_notes,
    row_frame::{Columns, reasons_beside, row_frame},
    statements::in_row,
};
use crate::{
    accounts::account_stamp,
    session::{
        Session,
        attention::RowPointed,
        attention_state::CaseRow,
        writing::{Leaving, plan_words},
    },
    shared::{
        palette::Palette,
        ui::{Button, Hover, IconButton, IconName, Pennant, dp, icon},
    },
    workspace::{OpenPanel, Reply},
};

/// How much room a row takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowForm {
    Line,
    TwoLines,
    /// On the first look.
    Found,
    /// For the 13th case and later.
    Short,
    /// Closed by the other side: dimmed, nothing left to do.
    Closed,
}

impl RowForm {
    pub fn open(position: usize, density: Density) -> Self {
        const IN_FULL: usize = 12;
        match density {
            _ if position >= IN_FULL => Self::Short,
            Density::Compact => Self::Line,
            Density::Comfortable => Self::TwoLines,
        }
    }

    fn height(self) -> f32 {
        match self {
            Self::Line | Self::Closed => 40.,
            Self::TwoLines => 56.,
            Self::Found => 30.,
            Self::Short => 28.,
        }
    }
}

#[derive(IntoElement)]
pub struct CaseLine {
    pub session: Entity<Session>,
    pub case: CaseRow,
    pub form: RowForm,
    pub now: DateTime<Utc>,
}

impl CaseLine {
    fn item(&self) -> ReturnItem {
        ReturnItem::Case(self.case.id)
    }

    /// The time left. The wedge says it by its length, the words exactly.
    fn time(&self, column: f32, cx: &App) -> AnyElement {
        let due = self.case.time_left(self.now);
        match self.form {
            RowForm::Short | RowForm::Closed => div()
                .pl(dp(24.))
                .text_color(Palette::of(cx).muted)
                .child(match self.form {
                    RowForm::Closed => t!("now.closed").into_owned(),
                    _ => due.words(),
                })
                .into_any_element(),
            form => {
                let height = if form == RowForm::Found { 26. } else { 34. };
                let words = if self.session.read(cx).is_cramped {
                    due.short_words()
                } else {
                    due.words()
                };
                Pennant::new(due.urgency(), words, height)
                    .at_most(column - 6.)
                    .into_any_element()
            }
        }
    }

    /// Done, Later and the way to answer. The last one is blue only in the row
    /// that has the attention, so that there is one blue button at a time. Where
    /// nobody is known to read answers, the mail is opened instead.
    fn tools(&self, is_active: bool, is_focused: bool, cx: &App) -> Div {
        let item = self.item();
        let tools = div().flex().flex_none().items_center().gap(dp(4.));
        let way = self.answer(is_active, is_focused, cx);
        if !is_active {
            return tools.child(way);
        }
        tools
            .child(Decision::Done.icon_button(&self.session, &item))
            .child(Decision::Later.icon_button(&self.session, &item))
            .child(div().pl(dp(4.)).child(way))
    }

    fn answer(&self, is_active: bool, is_focused: bool, cx: &App) -> AnyElement {
        let item = self.item();
        let has_panel = self.session.read(cx).panel_of(&item).is_some();
        let (symbol, label, action): (_, _, Act) = if has_panel {
            (
                IconName::ExternalLink,
                t!("case.open_panel"),
                |window, cx| {
                    window.dispatch_action(Box::new(OpenPanel), cx);
                },
            )
        } else if self.case.answer_way == AnswerWay::Mail {
            (IconName::Reply, t!("case.reply"), |window, cx| {
                window.dispatch_action(Box::new(Reply), cx);
            })
        } else {
            (IconName::Mail, t!("act.open"), |window, cx| {
                window.dispatch_action(Box::new(crate::workspace::OpenCurrent), cx);
            })
        };
        let session = self.session.clone();
        let act = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            session.update(cx, |session, cx| session.focus_item(item.clone(), cx));
            action(window, cx);
        };
        if is_active && self.session.read(cx).is_cramped {
            // The words of the row need the room more.
            return IconButton::new("answer", symbol, label)
                .outlined()
                .active(is_focused)
                .on_click(act)
                .into_any_element();
        }
        if is_active {
            let button = Button::new("answer", label)
                .small()
                .icon(symbol)
                .on_click(act);
            let button = if is_focused { button.primary() } else { button };
            return button.into_any_element();
        }
        div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .pr(dp(10.))
            .child(icon(symbol, dp(16.), Palette::of(cx).accent))
            .child(TextLink::new("answer", label, act))
            .into_any_element()
    }

    /// The row as one sentence for screen readers.
    fn sentence(&self, reasons: &str) -> String {
        let due = self.case.time_left(self.now);
        [
            t!("place.needs_me").into_owned(),
            due.words(),
            self.case.who.clone(),
            self.case.title.clone(),
            reasons.to_owned(),
        ]
        .join(", ")
    }

    fn what(&self, reasons: Vec<String>, cx: &App) -> Div {
        let weight = match self.form {
            RowForm::Short | RowForm::Closed => FontWeight::NORMAL,
            _ => FontWeight::SEMIBOLD,
        };
        let title = div()
            .truncate()
            .font_weight(weight)
            .child(self.case.title.clone());
        let reasons = reasons_beside(reasons, cx);
        let what = div().flex_1().min_w_0().overflow_hidden();
        match self.form {
            RowForm::TwoLines => what.child(title).child(reasons),
            RowForm::Short => what.child(title),
            _ => what
                .flex()
                .items_center()
                .gap(dp(10.))
                .child(title.flex_none().max_w_full())
                .child(reasons),
        }
    }
}

/// An answer that is written and not out.
fn leaving_words(leaving: Leaving) -> String {
    match leaving {
        Leaving::Soon => t!("case.answer_leaving"),
        Leaving::Planned(plan) => t!("outbox.answer_planned", time = plan_words(plan)),
        Leaving::Stuck => t!("case.answer_stuck"),
        Leaving::Unclear => t!("case.answer_unclear"),
    }
    .into_owned()
}

type Act = fn(&mut Window, &mut App);

impl RenderOnce for CaseLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let item = self.item();
        let session = self.session.read(cx);
        let is_open = self.form != RowForm::Closed;
        let is_focused = is_open && session.attention.cursor.as_ref() == Some(&item);
        let columns = Columns::of(session);
        let stamp = account_stamp(session, &self.case.account, 22.);
        let id = SharedString::from(format!("case {}", self.case.id.0)).into();
        let answer = session.answer_to(self.case.id).map(leaving_words);
        let hover = Hover::new(&id, window, cx).on_change({
            let (session, item) = (self.session.clone(), item.clone());
            move |is_over, cx| {
                let item = item.clone();
                session.update(cx, |_, cx| cx.emit(RowPointed { item, is_over }));
            }
        });
        let is_active = is_focused || hover.is_over();
        let mut reasons = in_row(case_notes(&self.case), &self.case.reasons, &self.case.title);
        if let Some(answer) = answer {
            // What the user did last comes before what they knew.
            reasons.insert(0, answer);
            reasons.truncate(2);
        }
        let weight = match self.form {
            RowForm::Short | RowForm::Closed => FontWeight::NORMAL,
            _ => FontWeight::SEMIBOLD,
        };
        let row = hover
            .track(row_frame(id, self.form.height(), is_focused, window, cx))
            .aria_label(self.sentence(&reasons.join(", ")))
            .on_click({
                let session = self.session.clone();
                move |_, _, cx| {
                    session.update(cx, |session, cx| session.open_item(item.clone(), cx));
                }
            })
            .child(
                div()
                    .w(dp(columns.who))
                    .flex_none()
                    .flex()
                    .child(self.time(columns.who, cx)),
            )
            .child(
                div()
                    .w(dp(columns.what - columns.who))
                    .pr(dp(12.))
                    .flex_none()
                    .truncate()
                    .font_weight(weight)
                    .child(self.case.who.clone()),
            )
            .child(self.what(reasons, cx))
            .when(
                is_open && (self.form != RowForm::Short || is_active),
                |row| row.child(self.tools(is_active, is_focused, cx).ml(dp(12.))),
            )
            .child(
                div()
                    .w(dp(34.))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .children(stamp),
            );
        if is_open {
            row
        } else {
            row.text_color(palette.muted)
        }
    }
}
