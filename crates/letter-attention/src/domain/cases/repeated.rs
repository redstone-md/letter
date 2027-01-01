//! The same work failed again: twelve runs of one build are one trouble.

use std::sync::LazyLock;

use letter_core::{PortError, SourceRange};
use regex::Regex;

use super::{matter::newest_text, title};
use crate::{
    domain::{
        organisation::registrable_or_self,
        phrase,
        structure::{fault, host_names},
        texts::Fields,
    },
    model::{
        case::Case,
        evidence::Evidence,
        facts::Facts,
        finding::{Finding, Loss, What},
        parties::Party,
        sender::Standing,
    },
    ports::ledger::Ledger,
};

const KIND: &str = "failure";
/// A longer log is not compared, so its mail keeps a case of its own.
const MAX_TEXT: usize = 32 * 1024;

/// "[mira/shop] Run failed: CI - main": repository, workflow and branch. Only
/// such a title says alone which work it was.
static NAMED_WORK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[[^\]\s/]+/[^\]\s/]+\] [^:]+: \S.* - \S+$").expect("constant pattern")
});
/// What differs between two runs of one work: links, commits, "#772", times,
/// days, and how long it took. Any other number may be the name of a server.
static RUN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)https?://\S+|\b\d{4}-\d\d-\d\d(?:t|\b)|\b\d{1,2}[./]\d{1,2}[./]\d{2,4}\b",
        r"|\b\d{1,2}\.? \p{L}{3,12}\.? \d{4}\b|#\d+\b|\b\d{1,2}:\d\d(?::\d\d)?(?:[.,]\d+)?z?\b",
        r"|\b[0-9a-f]{7,40}\b",
        r"|\b\d+(?:[.,]\d+)?[ \t]?(?:ms|s|sec\w*|sek\w*|min\w*|m|h|hrs?|hours?|std|stund\w*|heures?",
        r"|hor[ae]s?|ore|uur|hod\w*|god\w*|perc|óra|dakika|saat|λεπτ\w*|ώρ\w*|сек\w*|мин\w*|час\w*",
        r"|хв\w*|год\w*)\b",
    ))
    .expect("constant pattern")
});
/// How the losses of a failure begin, where they are no form that `fault` knows.
const FAILED: [&str; 24] = [
    "failed",
    "failure",
    "fehlgeschlagen",
    "gescheitert",
    "échou",
    "échec",
    "falló",
    "fallid",
    "fallit",
    "falhou",
    "nieudan",
    "nie powiod",
    "selhal",
    "zlyhal",
    "eșuat",
    "başarısız",
    "απέτυχ",
    "не удал",
    "неудач",
    "не вдал",
    "mislukt",
    "misslyck",
    "mislykk",
    "feilet",
];

/// The oldest open case about the same work. A report that says anything beyond
/// the failure has a case of its own.
pub(super) fn failed_again(
    evidence: &Evidence,
    facts: &Facts,
    numbers: &[String],
    ledger: &dyn Ledger,
) -> Result<Option<Case>, PortError> {
    let Some(work) = failed_work(evidence, facts).filter(|_| numbers.is_empty()) else {
        return Ok(None);
    };
    let open = ledger.open_about(&facts.sender.party, &work)?;
    let account = evidence.key.account();
    let mut same = open.into_iter().filter(|case| {
        !case.messages.contains(&evidence.key)
            && case.messages.iter().any(|key| key.account() == account)
    });
    Ok(same.next())
}

/// Which work a program reports as failed, and nothing else. A title alone,
/// "Backup failed", does not say it: then the text does, as far as two runs of
/// one work have it in common.
pub(super) fn failed_work(evidence: &Evidence, facts: &Facts) -> Option<String> {
    let content = &evidence.content;
    let is_report = facts.sender.standing == Standing::Proven
        && matches!(facts.sender.party, Party::Organisation(_))
        && facts.answers.is_none()
        && facts.gaps.is_empty()
        && is_mere_failure(evidence, facts);
    let text = newest_text(content);
    if !is_report || text.len() > MAX_TEXT {
        return None;
    }
    let title = without_run(&title(content));
    let mut work = Fields::new();
    work.add(&title);
    if !NAMED_WORK.is_match(&title) {
        work.add(&without_run(&text));
        // A link differs in each run, but not the site that it leads to.
        let mut hosts: Vec<_> = host_names(&text)
            .map(|host| registrable_or_self(&host))
            .collect();
        hosts.sort();
        hosts.dedup();
        work.list(hosts);
    }
    Some(format!("{KIND}: {}", work.finish()))
}

/// Whether the case stands for a failure and this mail did not open it.
pub(crate) fn is_known_failure(evidence: &Evidence, case: &Case) -> bool {
    let matter = case.content.matter.as_deref().unwrap_or_default();
    matter.starts_with(KIND) && case.messages.first() != Some(&evidence.key)
}

/// Whether something failed, nothing else is lost, no date is set, nothing is
/// asked for and nothing of the user named.
fn is_mere_failure(evidence: &Evidence, facts: &Facts) -> bool {
    let counted = || facts.text.findings.iter().filter(|found| found.counts);
    let is_fault = |found: &Finding| found.what == What::Loss(Loss::Fault);
    let mut losses = counted().filter(|found| matches!(found.what, What::Loss(_)));
    let has_failed = losses.any(|found| is_fault(found) || says_failed(evidence, found.source))
        || fault(&title(&evidence.content)).is_some();
    has_failed
        && counted().all(|found| match &found.what {
            // "Backup failed" is read as both; "the server will be suspended" is news.
            What::Loss(Loss::Suspended) => {
                says_failed(evidence, found.source)
                    || counted().any(|other| is_fault(other) && overlaps(other, found.source))
            }
            What::Loss(loss) => *loss == Loss::Fault,
            What::Deadline(_) | What::Names(_) | What::Demand | What::Request => false,
            _ => true,
        })
}

fn overlaps(finding: &Finding, source: SourceRange) -> bool {
    let other = finding.source;
    other.part == source.part && other.start < source.end && source.start < other.end
}

fn says_failed(evidence: &Evidence, source: SourceRange) -> bool {
    let text = evidence.content.text_of(source.part).unwrap_or_default();
    let words = text.get(source.start..source.end).unwrap_or_default();
    let words = words.to_lowercase();
    // "Error: Command "npm run build" exited with 1"
    let phrase = phrase::around(text, source.start..source.end);
    let phrase = phrase.and_then(|place| text.get(place));
    FAILED.iter().any(|failed| words.contains(failed))
        || phrase.is_some_and(|it| fault(it).is_some())
}

/// The words without what is new in each run, in small letters.
fn without_run(text: &str) -> String {
    let same = RUN.replace_all(text, "#");
    let words = same
        .split(|sign: char| sign.is_whitespace() || "()|".contains(sign))
        .filter(|word| !word.is_empty() && *word != "#");
    words.collect::<Vec<_>>().join(" ").to_lowercase()
}
