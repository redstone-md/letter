use letter_core::FactRecord;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
    approval::GateAnswer,
    facts::Facts,
    finding::Finding,
    placement::{Placement, UnclearGroup},
    reason::Reason,
};

/// The kind of the lines that hold a `Reason`.
pub const REASON: &str = "reason";
/// The kind of the line that holds an `UnclearGroup`.
pub const GROUP: &str = "group";
const FINDING: &str = "finding";
const FACTS: &str = "facts";
const GATE: &str = "gate";

/// An analysis as it is read back from `mail.db`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredAnalysis {
    /// The strongest first.
    pub reasons: Vec<Reason>,
    /// `None` when a newer or an older version wrote something else; the
    /// message then has to be analysed again.
    pub facts: Option<Facts>,
    pub group: Option<UnclearGroup>,
    pub gate: Option<GateAnswer>,
}

/// Puts facts and reasons into the neutral form that `mail.db` stores. Reasons
/// come first, so the strongest is the first line.
pub fn write_records(
    facts: &Facts,
    placement: &Placement,
) -> Result<Vec<FactRecord>, serde_json::Error> {
    let mut records = Vec::new();
    for reason in &placement.reasons {
        records.push(record(REASON, reason, reason.source)?);
    }
    if let Some(group) = &placement.group {
        records.push(record(GROUP, group, None)?);
    }
    if let Some(gate) = &placement.gate {
        records.push(record(GATE, gate, None)?);
    }
    records.push(plain(FactRecord::TYPE, facts.kind.word()));
    records.push(plain(FactRecord::STANDING, facts.sender.standing.word()));
    for mark in &facts.marks {
        records.push(plain(FactRecord::MARK, mark.word()));
    }
    for finding in &facts.text.findings {
        records.push(record(FINDING, finding, Some(finding.source))?);
    }
    // The findings have their own lines, so they are not written twice.
    let mut rest = facts.clone();
    rest.text.findings.clear();
    records.push(record(FACTS, &rest, None)?);
    Ok(records)
}

/// Reads what `write_records` wrote. Lines that are not understood are left
/// out: a missing reason is better than a message that cannot be opened.
pub fn read_records(records: &[FactRecord]) -> StoredAnalysis {
    let findings: Vec<Finding> = values(records, FINDING).collect();
    let facts = values::<Facts>(records, FACTS).next().map(|mut facts| {
        facts.text.findings = findings;
        facts
    });
    StoredAnalysis {
        reasons: values(records, REASON).collect(),
        facts,
        group: values(records, GROUP).next(),
        gate: values(records, GATE).next(),
    }
}

/// A line that `mail.db` understands as well.
fn plain(kind: &str, word: &str) -> FactRecord {
    FactRecord {
        kind: kind.to_owned(),
        value: word.to_owned(),
        source: None,
    }
}

fn record(
    kind: &str,
    value: &impl Serialize,
    source: Option<letter_core::SourceRange>,
) -> Result<FactRecord, serde_json::Error> {
    Ok(FactRecord {
        kind: kind.to_owned(),
        value: serde_json::to_string(value)?,
        source,
    })
}

fn values<T: DeserializeOwned + for<'de> Deserialize<'de>>(
    records: &[FactRecord],
    kind: &str,
) -> impl Iterator<Item = T> {
    records
        .iter()
        .filter(move |record| record.kind == kind)
        .filter_map(|record| serde_json::from_str(&record.value).ok())
}
