//! Yes, maybe or no below an invitation, and what others answered.

use chrono::Utc;
use gpui::{AnyElement, App, Context, Div, div, prelude::*};
use letter_core::{Attendance, CalendarMethod};
use letter_mail::{MeetingState, MessageId};
use rust_i18n::t;

use super::{super::Reader, meeting::Meeting};
use crate::{
    session::writing::MeetingReply,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{Button, IconName, dp, icon},
    },
};

const ANSWERS: [(Attendance, &str, &str); 3] = [
    (Attendance::Accepted, "accept-meeting", "meeting.accept"),
    (Attendance::Tentative, "maybe-meeting", "meeting.maybe"),
    (Attendance::Declined, "decline-meeting", "meeting.decline"),
];

impl Meeting {
    /// Whether an answer still means something to the organiser.
    pub(super) fn asks(&self) -> bool {
        let part = &self.part;
        let times = [&part.starts, &part.ends].into_iter().flatten();
        let last = times.filter_map(|time| time.at).max();
        let is_over = part.recurrence.is_empty() && last.is_some_and(|last| last < Utc::now());
        let is_valid = self.news.as_ref().is_none_or(|news| {
            matches!(
                news.state,
                MeetingState::Current | MeetingState::Changed { .. }
            )
        });
        part.method == CalendarMethod::Request
            && part.organiser.is_some()
            && !self.is_own
            && is_valid
            && !is_over
    }

    /// The last answer of the user, and whether it can be another one now.
    fn answer(&self) -> (Option<Attendance>, bool) {
        let known = self.news.as_ref().and_then(|news| news.own_answer);
        let given = self.given.map(|(given, is_out)| (Some(given), is_out));
        given.unwrap_or((known, true))
    }

    fn reply(&self, attendance: Attendance) -> MeetingReply {
        let part = &self.part;
        let title = part.title.split_whitespace().collect::<Vec<_>>().join(" ");
        // The organiser reads it, so it is the time that they wrote.
        let time = part.starts.as_ref().map(|starts| {
            let zone = if starts.is_whole_day {
                ""
            } else {
                &starts.zone
            };
            format!("{} {zone}", starts.written).trim().to_owned()
        });
        MeetingReply {
            attendance,
            title: title.chars().take(LONGEST).collect(),
            time: time.unwrap_or_default(),
            case: self.case,
        }
    }
}

/// Of a title in the subject of the answer.
const LONGEST: usize = 200;

impl Reader {
    /// The three answers, and whom they go to.
    pub(super) fn meeting_answers(meeting: &Meeting, cx: &Context<Self>) -> Option<Div> {
        let organiser = meeting.part.organiser.as_ref()?;
        if !meeting.asks() {
            return None;
        }
        let (given, can_change) = meeting.answer();
        let buttons = ANSWERS.map(|(attendance, id, label)| {
            let is_given = given == Some(attendance);
            let meeting = meeting.clone();
            let button = Button::new(id, t!(label)).small();
            let is_main = given.is_none() && !meeting.is_doubtful();
            let button = if is_main && attendance == Attendance::Accepted {
                button.primary()
            } else {
                button
            };
            button
                .disabled(is_given || !can_change)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let reply = meeting.reply(attendance);
                    this.with_message(meeting.message, cx, |session, message, cx| {
                        session.answer_meeting(message, reply, cx);
                    });
                }))
        });
        let palette = Palette::of(cx);
        let to = t!("meeting.answers_to", who = organiser.email).into_owned();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(dp(6.))
                .children(given.map(|given| answered(given, cx)))
                .child(div().flex().flex_wrap().gap(dp(6.)).children(buttons))
                .child(div().text_color(palette.muted).child(to)),
        )
    }

    /// The invitation that this one would replace, if its sender were known as
    /// well as the first one.
    pub(super) fn disputed(meeting: &Meeting, cx: &Context<Self>) -> Option<AnyElement> {
        let before = meeting.news.as_ref()?.disputes?;
        let words = t!("meeting.disputed").into_owned();
        let line = (before, words, "meeting.show_other");
        Some(Self::other_mail(usize::MAX, line, IconName::Alert, cx))
    }

    /// Other mail about the meeting that changes what this one says.
    pub(super) fn meeting_news(meeting: &Meeting, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(news) = &meeting.news else {
            return Vec::new();
        };
        let other = match news.state {
            MeetingState::Replaced { by } => Some((
                by,
                t!("meeting.replaced").into_owned(),
                "meeting.show_other",
            )),
            MeetingState::Cancelled { by } if by != meeting.message => Some((
                by,
                t!("meeting.called_off").into_owned(),
                "meeting.show_cancellation",
            )),
            _ => None,
        };
        let claim = news.claims.first().map(|id| {
            let words = t!("meeting.claims").into_owned();
            (*id, words, "meeting.show_other")
        });
        let dates = news.single_dates.first().map(|id| {
            let words = plural("meeting.single_dates", news.single_dates.len() as u64);
            (*id, words, "meeting.show_other")
        });
        let lines = [
            other.map(|line| (line, IconName::Info)),
            claim.map(|line| (line, IconName::Alert)),
            dates.map(|line| (line, IconName::Calendar)),
        ];
        let lines = lines.into_iter().flatten().enumerate();
        let lines = lines.map(|(index, (line, symbol))| Self::other_mail(index, line, symbol, cx));
        lines.chain(guests(meeting, cx)).collect()
    }

    fn other_mail(
        index: usize,
        (id, words, label): (MessageId, String, &str),
        symbol: IconName,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let color = if symbol == IconName::Alert {
            palette.signal
        } else {
            palette.ink
        };
        let show = Button::new(("other-meeting", index), t!(label).into_owned()).small();
        let show = show.on_click(cx.listener(move |this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.open_message(id, cx));
        }));
        div()
            .flex()
            .gap(dp(8.))
            .child(div().pt(dp(2.)).child(icon(symbol, dp(16.), color)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(dp(6.))
                    .child(div().min_w_0().child(words))
                    .child(show),
            )
            .into_any_element()
    }
}

fn answered(given: Attendance, cx: &App) -> Div {
    let (symbol, words) = match given {
        Attendance::Accepted => (IconName::Check, t!("meeting.accepted")),
        Attendance::Tentative => (IconName::Question, t!("meeting.tentative")),
        Attendance::Declined => (IconName::Close, t!("meeting.declined")),
    };
    div()
        .flex()
        .items_center()
        .gap(dp(8.))
        .child(icon(symbol, dp(16.), Palette::of(cx).ink))
        .child(words.into_owned())
}

/// Who said what. Only the organiser gets these answers.
fn guests(meeting: &Meeting, cx: &App) -> Vec<AnyElement> {
    let guests = meeting.news.iter().flat_map(|news| &news.guests);
    let named = |wanted: Attendance, label: &str| {
        let names = guests.clone().filter(|(_, answer)| *answer == wanted);
        let names: Vec<_> = names.map(|(who, _)| who.display_name()).collect();
        let words = || t!(label, names = names.join(", ")).into_owned();
        (!names.is_empty()).then(words)
    };
    let lines = [
        named(Attendance::Accepted, "meeting.guests.accepted"),
        named(Attendance::Tentative, "meeting.guests.tentative"),
        named(Attendance::Declined, "meeting.guests.declined"),
    ];
    let muted = Palette::of(cx).muted;
    let lines = lines.into_iter().flatten();
    let lines = lines.map(|words| div().text_color(muted).child(words).into_any_element());
    lines.collect()
}
