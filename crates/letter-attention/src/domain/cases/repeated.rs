//! The same work failed again: twelve runs of one build are one trouble.

use std::sync::LazyLock;

use chrono::{DateTime, Utc};
use letter_core::{PortError, SourceRange};
use regex::Regex;

use super::title;
use crate::{
    domain::structure::fault,
    model::{
        case::{Case, CaseState},
        evidence::Evidence,
        facts::Facts,
        finding::{Finding, Loss, What},
        parties::Party,
        sender::Standing,
    },
    ports::ledger::Ledger,
};

/// "Run failed: CI - main (abc1234)": each run has another commit.
static COMMIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*\([0-9a-f]{7,40}\)$").expect("constant pattern"));

/// The oldest open case about the same work. A report that says anything beyond
/// the failure has a case of its own.
pub(super) fn failed_again(
    evidence: &Evidence,
    facts: &Facts,
    numbers: &[String],
    ledger: &dyn Ledger,
) -> Result<Option<Case>, PortError> {
    let title = title(&evidence.content);
    let is_report = facts.sender.standing == Standing::Proven
        && matches!(facts.sender.party, Party::Organisation(_))
        && facts.answers.is_none()
        && numbers.is_empty()
        && fault(&title).is_some()
        && is_mere_failure(evidence, facts);
    if !is_report {
        return Ok(None);
    }
    let name = without_commit(&title);
    let open = ledger.cases(CaseState::NeedsMe, DateTime::<Utc>::MAX_UTC)?;
    let same = open.into_iter().filter(|case| {
        let content = &case.content;
        !case.messages.contains(&evidence.key)
            && content.party == facts.sender.party
            && content.case_number.is_none()
            && without_commit(&content.title) == name
    });
    Ok(same.min_by_key(|case| case.id.0))
}

/// Whether nothing else is lost, no date set and nothing of the user named.
fn is_mere_failure(evidence: &Evidence, facts: &Facts) -> bool {
    let counted = || facts.text.findings.iter().filter(|found| found.counts);
    counted().all(|found| match &found.what {
        // "Backup failed" is read as both; "the server will be suspended" is news.
        What::Loss(Loss::Suspended) => {
            says_failed(evidence, found.source)
                || counted().any(|other| {
                    other.what == What::Loss(Loss::Fault) && overlaps(other, found.source)
                })
        }
        What::Loss(loss) => *loss == Loss::Fault,
        What::Deadline(_) | What::Names(_) => false,
        _ => true,
    })
}

fn overlaps(finding: &Finding, source: SourceRange) -> bool {
    let other = finding.source;
    other.part == source.part && other.start < source.end && source.start < other.end
}

fn says_failed(evidence: &Evidence, source: SourceRange) -> bool {
    let text = evidence.content.text_of(source.part);
    let words = text.and_then(|text| text.get(source.start..source.end));
    words.is_some_and(|words| words.to_lowercase().contains("failed"))
}

fn without_commit(title: &str) -> &str {
    COMMIT
        .find(title)
        .map_or(title, |found| &title[..found.start()])
}
