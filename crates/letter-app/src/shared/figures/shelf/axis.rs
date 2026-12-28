//! The words on the shelf: the hours below it, and what a sheet stands for.

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{
    App, Bounds, Hsla, Pixels, Point, ShapedLine, SharedString, TextAlign, TextRun, Window, fill,
    point, size,
};
use letter_mail::Arrival;
use rust_i18n::t;

use super::{
    drawing::Frame,
    plan::{ShelfPlan, Span},
};
use crate::shared::{dates::DateLabel, plural::plural};

const EVERY: TimeDelta = TimeDelta::hours(2);
/// The shelf begins yesterday evening, so there are never many.
const MOST_HOURS: usize = 24;
/// A label with the air after it.
const ROOM: f32 = 52.;
const TEXT: f32 = 12.;
const LINE: f32 = 16.;

/// The hours of a plan: where each one begins, in `dp`.
pub(super) fn hours(plan: &ShelfPlan, mails: &[Arrival], span: Span) -> Vec<(f32, DateTime<Utc>)> {
    let mut hours: Vec<(f32, DateTime<Utc>)> = Vec::new();
    let mut next = span.since;
    for _ in 0..MOST_HOURS {
        if next >= span.until {
            break;
        }
        // Between the last sheet before the hour and the first one after it.
        let mail = mails.partition_point(|mail| mail.at < next);
        let mark = plan.mark_of(mail);
        let after = mark.map_or(span.width, |mark| plan.x(mark) - 3.);
        let before = mark.unwrap_or(plan.marks.len()).checked_sub(1);
        let before = before.map_or(0., |mark| plan.x(mark) + plan.step);
        let x = span.x(next, plan.step).max(before).min(after);
        let is_free = hours.last().is_none_or(|(last, _)| x - last >= ROOM);
        if is_free && x < span.width {
            hours.push((x, next));
        }
        next += EVERY;
    }
    hours
}

pub(super) fn paint(
    frame: &Frame,
    hours: &[(f32, DateTime<Utc>)],
    most: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let tones = frame.tones;
    let tick = tones.muted.opacity(0.5);
    let below = frame.base + frame.unit * 2.;
    let time = DateLabel::new(Utc::now()).time();
    let now = format!("{}, {time}", t!("shelf.now"));
    // The hours end where the present begins, however long its words are.
    let now = shape(frame, now, tones.text, window);
    let end = frame.right - now.width - frame.unit * ROOM;
    for (x, hour) in hours {
        let x = frame.left + frame.unit * *x;
        if x > end {
            break;
        }
        let mark = Bounds::new(point(x, frame.base), size(gpui::px(1.), frame.unit * 5.));
        window.paint_quad(fill(mark, tick));
        let at = point(x + frame.unit * 5., below);
        let label = shape(frame, DateLabel::new(*hour).time(), tones.muted, window);
        write(frame, &label, at, window, cx);
    }
    write(
        frame,
        &now,
        point(frame.right - now.width, below),
        window,
        cx,
    );
    if most > 1 {
        let note = shape(
            frame,
            plural("shelf.shared", most as u64),
            tones.muted,
            window,
        );
        write(
            frame,
            &note,
            point(frame.right - note.width, frame.top),
            window,
            cx,
        );
    }
}

fn shape(frame: &Frame, text: String, color: Hsla, window: &Window) -> ShapedLine {
    let text = SharedString::from(text);
    let run = TextRun {
        len: text.len(),
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text, frame.unit * TEXT, &[run], None)
}

fn write(frame: &Frame, line: &ShapedLine, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    // A label that cannot be drawn is missing, and the sheets still stand.
    line.paint(at, frame.unit * LINE, TextAlign::Left, None, window, cx)
        .ok();
}
