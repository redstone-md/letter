//! Reads `tests/corpus/*.txt`: `expected labels | subject :: text`.

use std::collections::BTreeSet;

use chrono_tz::Europe::Prague;
use letter_attention::{AnswerWay, AutomaticAnswer, DeadlineBasis, Loss, TextFacts, What};

pub struct Sample {
    pub line: usize,
    pub expected: BTreeSet<String>,
    /// Found or not, both are right.
    pub allowed: BTreeSet<String>,
    pub subject: String,
    pub text: String,
}

pub fn samples(file: &str) -> Vec<Sample> {
    file.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|(index, line)| {
            let (labels, mail) = line.split_once(" | ").expect("labels before the mail");
            let (subject, text) = mail.split_once(" :: ").expect("a subject before the text");
            let labels = labels.split_whitespace().filter(|label| *label != "-");
            let (allowed, expected): (Vec<_>, Vec<_>) =
                labels.partition(|label| label.starts_with('~'));
            Sample {
                line: index + 1,
                expected: expected.into_iter().map(normal).collect(),
                allowed: allowed.iter().map(|label| normal(&label[1..])).collect(),
                subject: subject.into(),
                text: text.replace("\\n", "\n"),
            }
        })
        .collect()
}

/// `at=2027-01-05` is the last minute of that day.
fn normal(label: &str) -> String {
    match label.split_once('=') {
        Some(("at" | "other", day)) if !day.contains('T') => format!("{label}T23:59"),
        _ => label.into(),
    }
}

/// What the rules found, in the words of the corpus.
pub fn labels(facts: &TextFacts) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = facts
        .findings
        .iter()
        .filter(|found| found.counts)
        .flat_map(|found| label(&found.what))
        .collect();
    found.extend(facts.automatic.map(|answer| {
        let name = match answer {
            AutomaticAnswer::Receipt => "receipt",
            AutomaticAnswer::Absence => "absence",
            AutomaticAnswer::Other => "automatic",
        };
        name.to_owned()
    }));
    found
}

fn label(what: &What) -> Vec<String> {
    let one = |name: &str| vec![name.to_owned()];
    match what {
        What::Question => one("question"),
        What::Request | What::Demand => one("ask"),
        What::Loss(loss) => one(match loss {
            Loss::Suspended => "suspended",
            Loss::Closed => "closed",
            Loss::Expires => "expires",
            Loss::Abuse => "abuse",
            Loss::Legal => "legal",
            Loss::Overdue => "overdue",
            Loss::PaymentFailed => "unpaid",
            Loss::Fault => "fault",
        }),
        What::Deadline(deadline) if deadline.basis == DeadlineBasis::AtOnce => one("now"),
        What::Deadline(deadline) => {
            let time = |at: chrono::DateTime<chrono::Utc>| {
                at.with_timezone(&Prague).format("%Y-%m-%dT%H:%M")
            };
            let first = deadline
                .at
                .map_or("unclear".into(), |at| format!("at={}", time(at)));
            let other = deadline
                .other_reading
                .map(|at| format!("other={}", time(at)));
            [Some(first), other].into_iter().flatten().collect()
        }
        What::CaseNumber(number) => vec![format!("case={number}")],
        What::AnswerWay(AnswerWay::Mail) => one("mail"),
        What::AnswerWay(AnswerWay::Panel) => one("panel"),
        What::Ended { is_fact: true } => one("ended"),
        What::Ended { is_fact: false } => one("ending"),
        What::SeeFile => one("file"),
        What::PointsElsewhere => one("elsewhere"),
        What::AnswerWay(AnswerWay::Unknown)
        | What::Names(_)
        | What::ExistingService
        | What::SaysMore
        | What::SeeQuote
        | What::Notable
        | What::Withdrawn => Vec::new(),
    }
}
