//! The list of failures of one collection, for whoever improves the rules.

use std::fmt::Write;

use letter_attention::{Finding, What};

use crate::{
    mailbox::Judged,
    sample::Sample,
    verdict::{Fault, found_day},
};

pub fn list(collection: &str, failures: &[String]) -> String {
    let mut text = format!(
        "# {collection}: {} failures in half A\n\nWritten by `measure_corpus`; the next run \
         replaces it.\n",
        failures.len()
    );
    for failure in failures {
        text.push('\n');
        text.push_str(failure);
    }
    text
}

pub fn failure(sample: &Sample, judged: &Judged, faults: &[Fault]) -> String {
    let faults: Vec<_> = faults.iter().map(|fault| fault.name()).collect();
    let placement = &judged.placement;
    let mut text = String::new();
    // Writing into a string cannot fail.
    let _ = write!(
        text,
        "## {id}: {faults}\n\n\
         - Subject: {subject}\n\
         - From: {name} <{from}>, {state:?}, {relation:?}{bulk}\n\
         - Expected: {expect:?}, due {due:?}. {why}\n\
         - Found: {place:?}, due {found:?}, language {language:?}\n",
        id = sample.id,
        faults = faults.join(", "),
        subject = sample.subject,
        name = sample.from_name,
        from = sample.from,
        state = sample.sender_state,
        relation = sample.relation,
        bulk = if sample.bulk { ", bulk" } else { "" },
        expect = sample.expect,
        due = sample.due,
        why = sample.why,
        place = placement.place,
        found = found_day(sample, judged),
        language = judged.facts.text.language,
    );
    for reason in &placement.reasons {
        let _ = writeln!(text, "- Reason: {:?} {:?}", reason.rule, reason.value);
    }
    for finding in &judged.facts.text.findings {
        let _ = writeln!(text, "- {}", describe(judged, finding));
    }
    let body = if sample.text.trim().is_empty() {
        let parts = &judged.evidence.content.alternatives;
        parts.first().map_or("", |part| part.text.as_str())
    } else {
        sample.text.as_str()
    };
    let _ = write!(text, "\n~~~text\n{}\n~~~\n", body.trim());
    text
}

fn describe(judged: &Judged, finding: &Finding) -> String {
    let what = match &finding.what {
        What::Deadline(deadline) => format!("Deadline {:?} {:?}", deadline.basis, deadline.at),
        what => format!("{what:?}"),
    };
    let source = finding.source;
    let words = judged
        .evidence
        .content
        .text_of(source.part)
        .and_then(|text| text.get(source.start..source.end))
        .unwrap_or_default();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let aside = if finding.counts { "" } else { ", set aside" };
    format!("Words ({:?}{aside}): {what}: \"{words}\"", source.part)
}
