//! Places in sum, time and size.

use std::time::Duration;

use chrono::TimeDelta;
use letter_attention::Place;
use letter_mail::PlaceCount;
use rust_i18n::t;

use super::{
    super::findings::Findings,
    html::{escape, section},
};
use crate::shared::{due::span, plural::grouped};

const TWO_MINUTES: Duration = Duration::from_secs(120);

pub fn places(places: &[PlaceCount]) -> String {
    let mut rows: Vec<_> = places
        .iter()
        .map(|count| (name(count.place), grouped(count.total)))
        .collect();
    let sum = places.iter().map(|count| count.total).sum();
    rows.push((t!("dry_run.places.all").into_owned(), grouped(sum)));
    let title = t!("dry_run.places.title");
    section(&title, &t!("dry_run.places.hint"), &facts(&rows))
}

fn name(place: Place) -> String {
    match place {
        Place::NeedsMe => t!("place.needs_me_short"),
        Place::Unclear => t!("place.unclear"),
        Place::Later => t!("place.later"),
        Place::Ordinary => t!("dry_run.places.ordinary"),
        Place::Quiet => t!("place.quiet"),
        Place::Spam => t!("place.spam"),
    }
    .into_owned()
}

pub fn section_of(findings: &Findings) -> String {
    let cost = &findings.cost;
    let tally = &cost.tally;
    let each = |bytes: u64, count: u64| size(bytes / count.max(1));
    let here = findings.mailboxes.iter().map(|it| it.local).sum();
    let mut rows = vec![
        (t!("dry_run.cost.time"), length(cost.elapsed)),
        (t!("dry_run.cost.downloaded"), size(cost.downloaded)),
        (
            t!("dry_run.cost.mail_file"),
            with_share(cost.mail_file, &each(cost.mail_file, here)),
        ),
        (
            t!("dry_run.cost.work_file"),
            with_share(cost.work_file, &each(cost.work_file, here)),
        ),
    ];
    if tally.analyses > 0 {
        let analyses = u64::from(tally.analyses);
        let milliseconds = tally.time.as_secs_f64() * 1000. / f64::from(tally.analyses);
        rows.push((t!("dry_run.cost.facts"), each(tally.fact_bytes, analyses)));
        let time = t!("dry_run.cost.milliseconds", count = decimal(milliseconds));
        rows.push((t!("dry_run.cost.analysis"), time.into_owned()));
    }
    if let Some(memory) = cost.memory {
        rows.push((t!("dry_run.cost.memory"), size(memory)));
    }
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(name, value)| (name.into_owned(), value))
        .collect();
    let hint = t!("dry_run.cost.hint");
    section(&t!("dry_run.cost.title"), &hint, &facts(&rows))
}

fn with_share(bytes: u64, each: &str) -> String {
    t!("dry_run.cost.share", size = size(bytes), each = each).into_owned()
}

fn facts(rows: &[(String, String)]) -> String {
    let rows: String = rows
        .iter()
        .map(|(name, value)| {
            let (name, value) = (escape(name), escape(value));
            format!("<tr><th scope=\"row\">{name}</th><td class=\"number\">{value}</td></tr>")
        })
        .collect();
    format!("<table class=\"facts\"><tbody>{rows}</tbody></table>")
}

/// `48 s`, `12 min`, `1 h 25 min`.
pub fn length(time: Duration) -> String {
    if time < TWO_MINUTES {
        return t!("dry_run.cost.seconds", count = time.as_secs().max(1)).into_owned();
    }
    let minutes =
        TimeDelta::minutes(i64::try_from(time.as_secs() / 60).unwrap_or(i64::MAX / 60_000));
    let rest = minutes - TimeDelta::hours(minutes.num_hours());
    if minutes < TimeDelta::hours(1) {
        return span(minutes);
    }
    let hours = t!("due.hours", count = minutes.num_hours());
    if rest.is_zero() {
        return hours.into_owned();
    }
    format!("{hours} {}", span(rest))
}

pub fn size(bytes: u64) -> String {
    const KILO: f64 = 1024.;
    let bytes = bytes as f64;
    let (number, unit) = if bytes < KILO * KILO {
        (bytes / KILO, "kilobytes")
    } else if bytes < KILO * KILO * KILO {
        (bytes / KILO / KILO, "megabytes")
    } else {
        (bytes / KILO / KILO / KILO, "gigabytes")
    };
    t!(format!("dry_run.cost.{unit}"), count = decimal(number)).into_owned()
}

/// One place behind the point, or the comma that Russian uses. Large numbers
/// need none.
pub fn decimal(number: f64) -> String {
    if number >= 100. {
        return grouped(number.round() as u64);
    }
    let text = format!("{number:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    text.replace('.', &t!("dry_run.cost.point"))
}
