//! Figures of days and weeks as tables.

use std::fmt::Write;

use letter_attention::Place;

use super::{
    Played,
    play::{Course, Day, Entry},
};
use crate::sample::Expected;

/// "After two weeks."
pub const SETTLED: usize = 14;
const A_WEEK: usize = 7;
/// The limits of specification 23.
const MOST_ROWS: f64 = 10.0;
const MOST_TOLD: f64 = 5.0;

type Figure = fn(&Day) -> usize;

const FIGURES: [(&str, Figure); 14] = [
    ("Unclear rows with new mail", |day| day.rows),
    ("... of them only noise", |day| day.noise_rows),
    ("Unclear rows not there before", |day| day.new_rows),
    ("Unclear rows at midnight", |day| day.standing),
    ("new cases", |day| day.new_cases),
    ("... of them noise", |day| day.false_cases),
    ("open cases at midnight", |day| day.open_cases),
    ("mails that ask for an alert", |day| day.alerts),
    ("notifications", |day| day.told),
    ("... of them only noise", |day| day.false_told),
    ("repeated notifications", |day| day.repeated),
    ("reminders of cases", |day| day.reminders),
    ("all sounds: told, repeated, reminders", |day| {
        day.told + day.repeated + day.reminders
    }),
    ("decisions of the user", |day| day.decided),
];

fn mean(days: &[Day], figure: Figure) -> f64 {
    let sum: usize = days.iter().map(figure).sum();
    let (sum, count) = (u32::try_from(sum), u32::try_from(days.len().max(1)));
    f64::from(sum.unwrap_or(u32::MAX)) / f64::from(count.unwrap_or(u32::MAX))
}

/// One column for each stream, averages a day after two weeks.
pub fn settled(played: &[Played], choose: fn(&Played) -> &Course) -> String {
    let mut text = head(played, "a day, from day 15 on");
    for (name, figure) in FIGURES {
        let _ = write!(text, "| {name} |");
        for stream in played {
            let days = &choose(stream).days;
            let days = &days[SETTLED.min(days.len())..];
            let _ = write!(text, " {:.1} |", mean(days, figure));
        }
        text.push('\n');
    }
    for (name, limit, figure) in [
        ("Unclear rows stay under 10", MOST_ROWS, FIGURES[0].1),
        ("notifications stay at 5 or less", MOST_TOLD, FIGURES[8].1),
    ] {
        let _ = write!(text, "| {name} (7 days together) |");
        for stream in played {
            let _ = write!(text, " {} |", falls(&choose(stream).days, limit, figure));
        }
        text.push('\n');
    }
    text
}

fn head(played: &[Played], first: &str) -> String {
    let mut text = format!("| {first} |");
    for stream in played {
        let _ = write!(text, " {}, {} boxes |", stream.name, stream.alone.accounts);
    }
    text.push_str("\n|---|");
    text.push_str(&"---:|".repeat(played.len()));
    text.push('\n');
    text
}

/// The day from which no week is above the limit any more.
fn falls(days: &[Day], limit: f64, figure: Figure) -> String {
    let weeks: Vec<_> = days.windows(A_WEEK).collect();
    let last_above = weeks.iter().rposition(|week| mean(week, figure) > limit);
    match last_above {
        None => "from day 1".into(),
        Some(last) if last + 1 == weeks.len() => "never".into(),
        Some(last) => format!("from day {}", last + 2),
    }
}

/// Averages of every week: rows, notifications, new cases.
pub fn weeks(course: &Course) -> String {
    let mut text = String::from("| week |");
    let weeks: Vec<_> = course.days.chunks(A_WEEK).collect();
    for number in 1..=weeks.len() {
        let _ = write!(text, " {number} |");
    }
    text.push_str("\n|---|");
    text.push_str(&"---:|".repeat(weeks.len()));
    text.push('\n');
    for at in [0, 2, 3, 4, 6, 8] {
        let (name, figure) = FIGURES[at];
        let _ = write!(text, "| {name} |");
        for week in &weeks {
            let _ = write!(text, " {:.1} |", mean(week, figure));
        }
        text.push('\n');
    }
    text
}

/// Where the mail of each kind stood when it came.
pub fn places(played: &[Played], choose: fn(&Played) -> &Course) -> String {
    let mut text = String::from(
        "| stream | kind | mails | Needs me | Unclear | ordinary | spam | own alert |\n\
         |---|---|---:|---:|---:|---:|---:|---:|\n",
    );
    for stream in played {
        let entries = &choose(stream).entries;
        for (name, wanted) in KINDS {
            let mails: Vec<_> = entries.iter().filter(|entry| wanted(entry)).collect();
            let of = |place| mails.iter().filter(|entry| entry.place == place).count();
            let heard = mails.iter().filter(|entry| entry.voice.is_heard()).count();
            let _ = writeln!(
                text,
                "| {} | {name} | {} | {} | {} | {} | {} | {heard} |",
                stream.name,
                mails.len(),
                of(Place::NeedsMe),
                of(Place::Unclear),
                of(Place::Ordinary),
                of(Place::Spam),
            );
        }
    }
    text
}

type Wanted = fn(&Entry) -> bool;

const KINDS: [(&str, Wanted); 5] = [
    ("vital", |entry| entry.is_vital),
    ("needs the user", |entry| {
        !entry.is_vital && entry.sample.expect == Expected::NeedsMe
    }),
    ("may be Unclear", |entry| {
        entry.sample.expect == Expected::UnclearOk
    }),
    ("ordinary", |entry| {
        entry.sample.expect == Expected::Ordinary
    }),
    ("spam", |entry| entry.sample.expect == Expected::Spam),
];
