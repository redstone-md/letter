//! The list of causes, for whoever makes the rules calmer.

use std::fmt::Write;

use letter_attention::Place;

use super::{
    Played,
    desk::CaseNews,
    lists::{example, groups, patterns, ranks, row_name, senders, words},
    play::{Course, Entry},
    ranking::Found,
    tables::{self, SETTLED},
    voice::Voice,
};
use crate::sample::Expected;

const EXAMPLES: usize = 3;

/// What a reader has to know to trust the figures.
const TERMS: &str = "\
Terms: a row is a line as the user sees it in Unclear, all accounts together. Decisions stand for \
one key on the newest mail of the first row, at 18:00. A cause is one condition of the rules that \
the mail did not meet, or a rule that fired; one mail can have several, so the counts add up to \
more than the mails. \"Alone\" is mail with that cause only; \"free with all above\" is mail \
that would be ordinary if this line and all lines before it were gone. Rows count once a day.\n\n\
Assumed: all mail comes to the inbox, spam as well, and the spam filter has learned nothing; the \
user named no objects and no important organisations; nobody closes a case; quiet hours are 22 to \
8; the time zone is Prague; daily digests are not counted; an ordinary code counts as a \
notification of noise.\n\n";

/// The figures alone.
pub fn figures(played: &[Played]) -> String {
    let mut text = String::new();
    for (name, choose) in RUNS {
        let _ = write!(
            text,
            "## {name}\n\n{}\n{}\n",
            tables::settled(played, choose),
            tables::places(played, choose),
        );
        important(&mut text, played, choose);
    }
    text
}

/// Picks one of the two courses of a stream.
type Choose = fn(&Played) -> &Course;

const RUNS: [(&str, Choose); 2] = [
    ("Nobody decides", |stream| &stream.alone),
    ("Five rows of Unclear are decided a day", |stream| {
        &stream.decided
    }),
];

pub fn causes(played: &[Played], history_days: u64) -> String {
    let mut text = format!(
        "# Why ordinary mail stands in the way\n\nWritten by `measure_corpus`; the next run \
         replaces it. {history_days} days were read as history before day 1. Examples and words \
         are of half A of the patterns only; half B is counted and never shown.\n\n{TERMS}{}",
        figures(played)
    );
    for stream in played {
        let _ = write!(
            text,
            "## Week by week: {}\n\nNobody decides:\n\n{}\nFive a day:\n\n{}\n",
            stream.name,
            tables::weeks(&stream.alone),
            tables::weeks(&stream.decided),
        );
    }
    for (name, choose) in RUNS {
        let all = found(played, choose);
        let noise = |wanted: &dyn Fn(&Entry) -> bool| -> Vec<Found<'_>> {
            let noise = all.iter().filter(|(_, entry)| entry.is_noise());
            noise.filter(|(_, it)| wanted(it)).copied().collect()
        };
        let _ = write!(text, "# {name}\n\n");
        let unclear = noise(&|entry| entry.place == Place::Unclear);
        let ordinary: Vec<_> = unclear
            .iter()
            .filter(|(_, entry)| entry.sample.expect == Expected::Ordinary)
            .copied()
            .collect();
        ranks(&mut text, "Ordinary mail in Unclear", &ordinary);
        let late: Vec<_> = ordinary
            .iter()
            .filter(|(_, entry)| entry.day >= SETTLED)
            .copied()
            .collect();
        ranks(&mut text, "The same, from day 15 on", &late);
        groups(&mut text, "Rows it stands in", &ordinary, |(_, entry)| {
            row_name(entry).into()
        });
        let cases = noise(&|entry| entry.news == CaseNews::Opened);
        ranks(&mut text, "Cases opened by noise", &cases);
        let joined =
            noise(&|entry| entry.place == Place::NeedsMe && entry.news != CaseNews::Opened);
        ranks(
            &mut text,
            "Noise that joined or brought back a case",
            &joined,
        );
        let loud = noise(&|entry| matches!(entry.voice, Voice::Alert(..)));
        groups(&mut text, "Alerts of noise", &loud, |(_, entry)| {
            format!("{:?}, {:?}", entry.voice, entry.sample.expect)
        });
        ranks(&mut text, "Causes of these alerts", &loud);
        if name == RUNS[0].0 {
            let held = noise(&|entry| matches!(entry.place, Place::Unclear | Place::NeedsMe));
            senders(&mut text, &held);
            patterns(&mut text, &held);
            words(&mut text, &held);
        }
    }
    check(&mut text, played);
    text
}

fn found(played: &[Played], choose: Choose) -> Vec<Found<'_>> {
    let mut all = Vec::new();
    for stream in played {
        let entries = choose(stream).entries.iter();
        all.extend(entries.map(|entry| (stream.name.as_str(), entry)));
    }
    all
}

/// Important mail that nobody saw, or that came without a sound.
fn important(text: &mut String, played: &[Played], choose: Choose) {
    text.push_str("Important mail:\n\n");
    for stream in played {
        let course = choose(stream);
        let is_open = |place| matches!(place, Place::NeedsMe | Place::Unclear);
        let count = |wanted: &dyn Fn(&&Entry) -> bool| course.entries.iter().filter(wanted).count();
        let missed = |vital: bool| {
            count(&|entry| {
                entry.sample.expect == Expected::NeedsMe
                    && entry.is_vital == vital
                    && !is_open(entry.place)
            })
        };
        let in_groups =
            count(&|entry| entry.is_vital && entry.row_size > 1 && !entry.voice.is_heard());
        let silent = count(&|entry| entry.is_vital && !entry.voice.is_heard());
        let _ = writeln!(
            text,
            "- {}: out of sight when it came: {} vital, {} other. Taken away by a decision about \
             other mail: {}. Vital without an alert: {silent}, of them inside a row that stood \
             there already: {in_groups}. {}",
            stream.name,
            missed(true),
            missed(false),
            course.swept.len(),
            delays(&course.entries),
        );
        for entry in course.entries.iter().filter(|entry| {
            entry.sample.expect == Expected::NeedsMe && !is_open(entry.place) && entry.may_be_shown
        }) {
            let kind = if entry.is_vital { "VITAL" } else { "missed" };
            let _ = writeln!(text, "  - {kind} {}", example(entry, None));
        }
    }
    let waited: Vec<i64> = played
        .iter()
        .flat_map(|stream| choose(stream).waited.iter().copied())
        .collect();
    if !waited.is_empty() {
        let late = waited.iter().filter(|days| **days > 0).count();
        let longest = waited.iter().max().copied().unwrap_or_default();
        let _ = writeln!(
            text,
            "- {} rows were decided, {late} of them later than on the day of their newest mail, \
             the longest after {longest} days.",
            waited.len()
        );
    }
    text.push('\n');
}

/// How soon a notification spoke of the vital mails.
fn delays(entries: &[Entry]) -> String {
    let vital = entries.iter().filter(|entry| entry.is_vital);
    let mut told: Vec<_> = vital
        .clone()
        .filter_map(|entry| Some((entry.told_at? - entry.at).num_minutes()))
        .collect();
    told.sort_unstable();
    let within = |minutes| told.iter().filter(|delay| **delay <= minutes).count();
    format!(
        "Vital told within 15 minutes: {}, within 3 hours: {}, within 12 hours: {}, ever: {} of {}.",
        within(15),
        within(3 * 60),
        within(12 * 60),
        told.len(),
        vital.count(),
    )
}

/// The causes are read from the facts a second time, and may disagree.
fn check(text: &mut String, played: &[Played]) {
    text.push_str("# Check of this program\n\n");
    for (name, choose) in RUNS {
        let all = found(played, choose);
        let strange: Vec<_> = all
            .iter()
            .filter(|(_, entry)| !entry.is_explained)
            .collect();
        let _ = writeln!(
            text,
            "- {name}: the causes found do not fit the place of {} of {} mails.",
            strange.len(),
            all.len()
        );
        for (_, entry) in strange.iter().take(EXAMPLES) {
            let causes: Vec<_> = entry.causes.iter().map(|it| it.name.as_str()).collect();
            let _ = writeln!(
                text,
                "  - `{}` {:?}: {causes:?}",
                entry.sample.id, entry.place
            );
        }
    }
}
