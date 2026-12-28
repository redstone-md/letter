//! One mail with everything that the rules found in it.

use std::fmt::Write;

use letter_attention::{Heard, Language, What};

use crate::{
    mailbox::Judged,
    sample::Sample,
    verdict::{self, Fault},
};

pub fn mail(sample: &Sample, judged: &Judged, heard: &Heard, faults: &[Fault]) -> String {
    let mut out = String::new();
    let faults: Vec<&str> = faults.iter().map(|fault| fault.name()).collect();
    let state = if faults.is_empty() {
        "right".to_owned()
    } else {
        faults.join(", ")
    };
    let codes = |languages: &[Language]| {
        let codes: Vec<&str> = languages.iter().map(|language| language.code()).collect();
        codes.join(" ")
    };
    // Writing to a string cannot fail.
    let _ = writeln!(out, "\n== {}  {state}", sample.id);
    let _ = writeln!(out, "subject   {}", sample.subject);
    let _ = writeln!(out, "expected  {:?}, due {:?}", sample.expect, sample.due);
    let day = verdict::found_day(sample, judged);
    let _ = writeln!(out, "found     {:?}, due {day:?}", judged.placement.place);
    let language = heard.language.map_or("not sure", Language::code);
    let (likely, packs) = (codes(&heard.likely), codes(&heard.packs));
    let _ = writeln!(
        out,
        "language  {language}; sounds like {likely}; read with {packs}"
    );
    let _ = writeln!(out, "why       {}", sample.why);
    for finding in &judged.facts.text.findings {
        let what = match &finding.what {
            What::Deadline(deadline) => format!("Deadline {:?} {:?}", deadline.basis, deadline.at),
            other => format!("{other:?}"),
        };
        let source = finding.source;
        let text = judged.evidence.content.text_of(source.part);
        let source = text.and_then(|text| text.get(source.start..source.end));
        let quote = source.unwrap_or_default().replace('\n', " / ");
        let weight = if finding.counts {
            ""
        } else {
            " (does not count)"
        };
        let _ = writeln!(out, "  {what}{weight}: {quote}");
    }
    let rules: Vec<String> = judged
        .placement
        .reasons
        .iter()
        .map(|reason| format!("{:?}", reason.rule))
        .collect();
    let _ = write!(out, "  reasons: {}", rules.join(", "));
    out
}
