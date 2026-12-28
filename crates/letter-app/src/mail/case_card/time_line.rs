//! From the moment the time began to the moment it ends.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{App, Bounds, Div, Pixels, canvas, div, point, prelude::*, px, relative, size};
use letter_attention::DeadlineBasis;
use rust_i18n::t;

use super::super::dossier::CaseFile;
use crate::shared::{
    dates::DateLabel,
    due::{Due, span},
    palette::Palette,
    ui::{TypeScale, dp},
};

/// Closer together the ticks would become a grey bar.
const MOST_TICKS: i64 = 48;
/// The labels of the ends keep this share of the width free of "now".
const LABEL: f32 = 0.3;
/// The mark of a reminder.
const RING: Pixels = px(10.);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeLine {
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    now: DateTime<Utc>,
    /// Told on the way, past ones too.
    reminders: Vec<DateTime<Utc>>,
}

impl CaseFile {
    /// The same step and words as in the lists.
    pub fn time_left(&self, now: DateTime<Utc>) -> Due {
        let content = &self.case.content;
        match &content.due {
            Some(due) => match due.at {
                Some(at) if content.has_countdown => Due::new(Some(at), now),
                Some(at) if !due.is_uncertain && due.other_reading.is_none() => {
                    Due::stated(at, now)
                }
                _ => Due::unsure(now),
            },
            None if content.consequence.is_some() => Due::today(now),
            None => Due::new(None, now),
        }
    }

    pub fn time_line(&self, now: DateTime<Utc>) -> Option<TimeLine> {
        let due = self.case.content.due.as_ref()?;
        let from = match due.basis {
            DeadlineBasis::Within { from, .. } => from,
            _ => self.case.opened_at,
        };
        let to = due.at?;
        // After the end there is nothing left to divide.
        let is_between = |at: &DateTime<Utc>| from < *at && *at < to;
        let reminders = self.reminders.iter().copied().filter(is_between).collect();
        (from < now && now < to).then_some(TimeLine {
            from,
            to,
            now,
            reminders,
        })
    }
}

impl TimeLine {
    fn share(&self, at: DateTime<Utc>) -> f32 {
        let part = (at - self.from).num_seconds() as f32;
        part / (self.to - self.from).num_seconds().max(1) as f32
    }

    /// Hours, or days when there are too many hours.
    fn ticks(&self) -> Vec<f32> {
        let whole = self.to - self.from;
        let step = [TimeDelta::hours(1), TimeDelta::days(1), TimeDelta::weeks(1)]
            .into_iter()
            .find(|step| whole.num_seconds() / step.num_seconds() <= MOST_TICKS);
        let Some(step) = step else {
            return Vec::new();
        };
        let count = whole.num_seconds() / step.num_seconds();
        let part = step.num_seconds() as f32 / whole.num_seconds().max(1) as f32;
        (0..=count).map(|index| index as f32 * part).collect()
    }

    pub fn show(&self, cx: &App) -> Div {
        let palette = Palette::of(cx);
        let share = self.share(self.now);
        let label = |at| {
            div()
                .flex_none()
                .text_color(palette.muted)
                .child(DateLabel::new(at).moment())
        };
        let now = div()
            .absolute()
            .top_0()
            .whitespace_nowrap()
            .child(t!("card.now").into_owned())
            .map(|this| {
                if share < 0.5 {
                    this.left(relative(share)).pl(dp(6.))
                } else {
                    this.right(relative(1. - share)).pr(dp(6.))
                }
            });
        let passed = t!(
            "card.passed_of",
            passed = span(self.now - self.from),
            whole = span(self.to - self.from)
        );
        let picture = div()
            .id("time-line")
            .role(gpui::Role::Image)
            .aria_label(passed.into_owned())
            .type_note()
            .child(
                div()
                    .relative()
                    .h(dp(16.))
                    .flex()
                    .justify_between()
                    .child(label(self.from).when(share < LABEL, Styled::invisible))
                    .child(label(self.to).when(share > 1. - LABEL, Styled::invisible))
                    .child(now),
            )
            .child(self.bar(cx));
        div().child(picture).children(self.reminder_words(cx))
    }

    /// Only what is still to come.
    fn reminder_words(&self, cx: &App) -> Option<Div> {
        let to_come = self.reminders.iter().filter(|at| **at > self.now);
        let times: Vec<_> = to_come.map(|at| DateLabel::new(*at).moment()).collect();
        let words = t!("card.reminds", times = times.join(" · "));
        let line = div()
            .mt(dp(4.))
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(words.into_owned());
        (!times.is_empty()).then_some(line)
    }

    fn bar(&self, cx: &App) -> Div {
        let palette = Palette::of(cx);
        let (share, ticks) = (self.share(self.now), self.ticks());
        let rings: Vec<_> = self.reminders.iter().map(|at| self.share(*at)).collect();
        div().h(dp(22.)).child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window, _| {
                    let at = |share: f32| bounds.left() + bounds.size.width * share;
                    let mut fill = |left: Pixels, top: f32, width: Pixels, height: f32, color| {
                        let place = point(left, bounds.top() + px(top));
                        let shape = Bounds::new(place, size(width, px(height)));
                        window.paint_quad(gpui::fill(shape, color));
                    };
                    for tick in &ticks {
                        let left = at(*tick).min(bounds.right() - px(1.));
                        fill(left, 4., px(1.), 6., palette.border_strong);
                    }
                    let middle = at(share);
                    fill(bounds.left(), 10., middle - bounds.left(), 6., palette.ink);
                    fill(middle, 10., bounds.right() - middle, 6., palette.sun);
                    fill(middle - px(1.), 1., px(2.), 19., palette.text);
                    for ring in &rings {
                        let corner =
                            point(at(*ring) - RING / 2., bounds.top() + px(13.) - RING / 2.);
                        let shape = Bounds::new(corner, size(RING, RING));
                        let ring = gpui::fill(shape, palette.surface)
                            .corner_radii(RING / 2.)
                            .border_widths(px(2.))
                            .border_color(palette.text);
                        window.paint_quad(ring);
                    }
                },
            )
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_hours_first_and_days_later() {
        let from = Utc::now();
        let line = |hours| TimeLine {
            from,
            to: from + TimeDelta::hours(hours),
            now: from + TimeDelta::hours(6),
            reminders: Vec::new(),
        };

        assert_eq!(line(24).ticks().len(), 25);
        assert_eq!(line(24 * 14).ticks().len(), 15);
        let day = line(24);
        assert!((day.share(day.now) - 0.25).abs() < 0.001);
    }
}
