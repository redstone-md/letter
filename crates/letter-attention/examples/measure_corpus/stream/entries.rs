//! One line for each mail of a stream, for looking into a figure.

use std::{
    fmt::Write as _,
    hash::{DefaultHasher, Hash, Hasher},
};

use chrono::NaiveDate;

use super::{
    Played,
    lists::row_name,
    play::{Course, Entry},
};

/// Half B keeps only what can be counted: no id, no sender and no words.
pub fn table(played: &[Played]) -> String {
    let mut lines = String::from(
        "stream\tcourse\tday\thalf\texpect\tvital\tplace\tlast\trow\trow_size\tgroup\tnews\t\
         voice\ttold_after\tdue\tdue_found\ttemplate\tcauses\treasons\tid\tfrom\tsubject\n",
    );
    for stream in played {
        for (name, course) in [("alone", &stream.alone), ("decided", &stream.decided)] {
            add(&mut lines, &stream.name, name, course);
        }
    }
    lines
}

fn add(lines: &mut String, stream: &str, name: &str, course: &Course) {
    for entry in &course.entries {
        let _ = writeln!(
            lines,
            "{stream}\t{name}\t{}\t{}\t{:?}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{}",
            entry.day,
            if entry.may_be_shown { "A" } else { "B" },
            entry.sample.expect,
            entry.is_vital,
            entry.place,
            entry.last_place,
            entry.row.as_ref().map_or(0, short),
            entry.row_size,
            row_name(entry),
            entry.news,
            entry.voice,
            entry
                .told_at
                .map_or_else(String::new, |at| (at - entry.at).num_minutes().to_string()),
            shown(entry.sample.due),
            shown(entry.due),
            described(entry).join("\t"),
        );
    }
}

fn shown(day: Option<NaiveDate>) -> String {
    day.map_or_else(String::new, |day| day.to_string())
}

fn described(entry: &Entry) -> [String; 6] {
    let causes: Vec<_> = entry.causes.iter().map(|it| it.name.as_str()).collect();
    let template = format!("{:08x}", short(&entry.template) >> 32);
    if !entry.may_be_shown {
        let hidden = String::new;
        let causes = causes.join(" | ");
        return [
            template,
            causes,
            entry.why.clone(),
            hidden(),
            hidden(),
            hidden(),
        ];
    }
    [
        entry.template.replace(['\t', '\n'], " "),
        causes.join(" | "),
        entry.why.clone(),
        entry.sample.id.clone(),
        entry.sample.from.clone(),
        entry.sample.subject.replace(['\t', '\n'], " "),
    ]
}

fn short(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
