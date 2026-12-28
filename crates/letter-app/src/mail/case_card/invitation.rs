//! The card of an invitation: when, where, how often, and what changed since
//! the last one (section 5.7).

use gpui::{Context, Div, div, prelude::*};
use letter_core::{Attachment, CalendarMethod, CalendarPart, CalendarTime};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{super::Reader, INSET, actions::Action, frame, recurrence::Recurrence};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    plural::plural,
    ui::{IconName, TypeScale, dp, icon},
};

/// An invitation in the open thread.
#[derive(Debug, Clone)]
pub struct Meeting {
    pub message: MessageId,
    pub part: CalendarPart,
    /// The time an earlier version of it named.
    pub was: Option<CalendarTime>,
    /// Its file among the attachments of the message.
    pub file: Option<usize>,
    /// It still waits for the user.
    pub is_open: bool,
}

impl Meeting {
    pub fn file_among(attachments: &[Attachment]) -> Option<usize> {
        attachments.iter().position(|file| {
            matches!(
                file.media_type.as_str(),
                "text/calendar" | "application/ics"
            ) || file.name.to_lowercase().ends_with(".ics")
        })
    }

    fn is_cancelled(&self) -> bool {
        self.part.method == CalendarMethod::Cancel
    }

    /// `Thu 7 Jan 2027, 10:00–10:45`, in the time of the reader.
    fn when(&self) -> Option<String> {
        let starts = self.part.starts.as_ref()?;
        let Some(at) = starts.at else {
            return Some(starts.written.clone());
        };
        if starts.is_whole_day {
            return Some(day_of(starts));
        }
        let from = DateLabel::new(at);
        let until = self.part.ends.as_ref().and_then(|ends| ends.at);
        Some(match until.map(DateLabel::new) {
            Some(until) if until.date() == from.date() => {
                format!("{}–{}", from.exact(), until.time())
            }
            Some(until) => format!("{} – {}", from.exact(), until.exact()),
            None => from.exact(),
        })
    }

    /// How the organiser wrote the time, when it reads differently here.
    fn zone_note(&self) -> Option<String> {
        let starts = self.part.starts.as_ref()?;
        let Some(at) = starts.at else {
            return Some(t!("meeting.zone_unknown").into_owned());
        };
        let (_, written) = starts.written.split_once(' ')?;
        let differs = !starts.is_whole_day && DateLabel::new(at).time() != written;
        differs.then(|| t!("meeting.your_time", time = written, zone = starts.zone).into_owned())
    }

    fn change_note(&self) -> Option<String> {
        let was = self.was.as_ref()?;
        let was = match was.at {
            Some(_) if was.is_whole_day => day_of(was),
            Some(at) => {
                let (was, now) = (DateLabel::new(at), self.part.starts.as_ref()?.at);
                let is_same_day = now.is_some_and(|now| DateLabel::new(now).date() == was.date());
                if is_same_day { was.time() } else { was.exact() }
            }
            None => was.written.clone(),
        };
        Some(t!("meeting.changed", was = was).into_owned())
    }

    /// How often, where, and with how many people.
    fn details(&self) -> Option<String> {
        let part = &self.part;
        let people = part.attendees.len() as u64;
        let parts = [
            Recurrence::read(&part.recurrence).map(|often| often.words()),
            Some(part.location.clone()),
            (people > 0).then(|| plural("meeting.people", people)),
        ];
        let parts: Vec<_> = parts
            .into_iter()
            .flatten()
            .filter(|text| !text.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// A whole day belongs to no time zone.
fn day_of(time: &CalendarTime) -> String {
    let day = time.written.split(' ').next().unwrap_or_default();
    chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map_or_else(|_| time.written.clone(), DateLabel::whole_day)
}

impl Reader {
    pub(in crate::mail) fn meeting_card(&self, meeting: &Meeting, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let part = &meeting.part;
        let muted = |text: String| div().text_color(palette.muted).child(text);
        let title = if meeting.is_cancelled() {
            t!("meeting.cancelled")
        } else {
            t!("meeting.title")
        };
        let from = part
            .organiser
            .as_ref()
            .map(|person| muted(t!("meeting.from", who = person.display_name()).into_owned()));
        let when = meeting.when().map(|when| {
            div()
                .type_heading()
                .when(meeting.is_cancelled(), Styled::line_through)
                .child(when)
        });
        let changed = meeting.change_note().map(|note| {
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .child(icon(IconName::Clock, dp(16.), palette.ink))
                .child(note)
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(dp(2.))
            .child(muted(title.into_owned()))
            .child(div().type_heading().child(part.title.clone()))
            .children(when)
            .children(meeting.zone_note().map(muted))
            .children(changed)
            .children(meeting.details().map(|details| div().child(details)))
            .children(from);
        let head = div()
            .flex()
            .gap(dp(12.))
            .child(
                div()
                    .pt(dp(2.))
                    .child(icon(IconName::Calendar, dp(16.), palette.ink)),
            )
            .child(words);
        frame(cx).child(
            div()
                .p(dp(14.))
                .pl(dp(INSET))
                .flex()
                .flex_col()
                .gap(dp(12.))
                .child(head)
                .child(Self::meeting_buttons(meeting, cx)),
        )
    }

    fn meeting_buttons(meeting: &Meeting, cx: &Context<Self>) -> Div {
        let message = meeting.message;
        let save = meeting.file.map(|index| {
            Action::new("save-meeting", IconName::Download, t!("meeting.save")).show(
                false,
                cx,
                move |this, _, cx| {
                    this.with_message(message, cx, |session, message, cx| {
                        session.save_attachment(message, index, cx);
                    });
                },
            )
        });
        let reply = (!meeting.is_cancelled()).then(|| {
            Action::new("reply-meeting", IconName::Reply, t!("card.reply"))
                .key("R")
                .show(true, cx, |this, window, cx| this.focus_reply(window, cx))
        });
        let done = meeting.is_open.then(|| {
            Action::new("done-meeting", IconName::Check, t!("act.done"))
                .key("D")
                .show(false, cx, |this, _, cx| this.finish(cx))
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .children(reply)
            .children(save)
            .children(done)
    }
}
