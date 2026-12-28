//! Recall and false alarms, counted for each group of labels.

use std::{collections::BTreeMap, fmt};

use super::corpus::Sample;

#[derive(Debug, Default, Clone, Copy)]
pub struct Tally {
    pub expected: u32,
    pub hit: u32,
    pub extra: u32,
}

impl Tally {
    pub fn recall(self) -> f64 {
        ratio(self.hit, self.expected)
    }
}

fn ratio(part: u32, whole: u32) -> f64 {
    if whole == 0 {
        return 1.0;
    }
    f64::from(part) / f64::from(whole)
}

#[derive(Debug, Default)]
pub struct Score {
    pub groups: BTreeMap<&'static str, Tally>,
    pub mails: u32,
    /// Mails that expect a loss, a demand or a date, and those of them where
    /// at least one was found: these cannot become ordinary mail.
    pub urgent: Tally,
    /// Mails that ask for nothing, and those with a loss or date all the same.
    pub calm: u32,
    pub false_alarms: u32,
    pub mistakes: Vec<String>,
}

const GROUPS: [(&str, &[&str]); 6] = [
    (
        "loss",
        &[
            "suspended",
            "closed",
            "expires",
            "abuse",
            "legal",
            "overdue",
            "unpaid",
        ],
    ),
    ("ask", &["ask"]),
    ("question", &["question"]),
    ("date", &["at", "other", "now", "unclear"]),
    ("automatic", &["receipt", "absence", "automatic"]),
    (
        "other",
        &[
            "ended",
            "ending",
            "case",
            "file",
            "elsewhere",
            "panel",
            "mail",
        ],
    ),
];

fn group(label: &str) -> &'static str {
    let name = label.split('=').next().unwrap_or(label);
    let found = GROUPS.iter().find(|(_, names)| names.contains(&name));
    found.expect("a known label").0
}

impl Score {
    pub fn add(&mut self, sample: &Sample, found: &std::collections::BTreeSet<String>) {
        self.mails += 1;
        for label in &sample.expected {
            let tally = self.groups.entry(group(label)).or_default();
            tally.expected += 1;
            tally.hit += u32::from(found.contains(label));
        }
        let extra: Vec<_> = found
            .iter()
            .filter(|label| !sample.expected.contains(*label) && !sample.allowed.contains(*label))
            .collect();
        for label in &extra {
            self.groups.entry(group(label)).or_default().extra += 1;
        }
        let missing: Vec<_> = sample.expected.difference(found).collect();
        if !(missing.is_empty() && extra.is_empty()) {
            self.mistakes.push(format!(
                "line {}: missing {missing:?} extra {extra:?}: {} :: {}",
                sample.line, sample.subject, sample.text
            ));
        }
        let is_urgent = |label: &String| matches!(group(label), "loss" | "date");
        if sample.expected.iter().any(is_urgent) {
            self.urgent.expected += 1;
            self.urgent.hit += u32::from(found.iter().any(is_urgent));
        } else {
            self.calm += 1;
            self.false_alarms += u32::from(extra.into_iter().any(is_urgent));
        }
    }

    pub fn recall(&self, group: &str) -> f64 {
        self.groups.get(group).copied().unwrap_or_default().recall()
    }

    pub fn false_alarm_rate(&self) -> f64 {
        ratio(self.false_alarms, self.calm)
    }
}

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} mails; urgent seen {}/{}; false alarms {}/{};",
            self.mails, self.urgent.hit, self.urgent.expected, self.false_alarms, self.calm
        )?;
        for (name, tally) in &self.groups {
            write!(
                f,
                " {name} {}/{} +{}",
                tally.hit, tally.expected, tally.extra
            )?;
        }
        Ok(())
    }
}
