//! Whole invented mails through parser, word rules, sender check and placement.
//!
//! The mails were chosen from half A of large collections, see the example
//! `measure_corpus`. About three of four were judged wrongly when they were
//! chosen, and `known_gaps.txt` names them with the way in which they are
//! wrong. Whoever closes a gap takes its line out, so that it stays closed.
//! A line may only be added for a new mail.

#[path = "memory/history.rs"]
mod history;
#[path = "memory/ledger.rs"]
mod ledger;
#[allow(dead_code, reason = "the example `measure_corpus` reads the times")]
#[path = "whole_mail/mailbox.rs"]
mod mailbox;
#[path = "whole_mail/post.rs"]
mod post;
#[path = "whole_mail/sample.rs"]
mod sample;
#[path = "whole_mail/verdict.rs"]
mod verdict;

use std::collections::BTreeMap;

use letter_attention::WordRules;

use crate::{mailbox::Judge, verdict::Fault};

const MAILS: [(&str, &str); 5] = [
    ("cs", include_str!("whole_mail/mails/cs.jsonl")),
    ("en", include_str!("whole_mail/mails/en.jsonl")),
    ("ru", include_str!("whole_mail/mails/ru.jsonl")),
    ("uk", include_str!("whole_mail/mails/uk.jsonl")),
    ("other", include_str!("whole_mail/mails/other.jsonl")),
];

/// One line a mail: its id, a colon and the names of its faults.
const KNOWN_GAPS: &str = include_str!("whole_mail/known_gaps.txt");

#[test]
fn every_mail_is_judged_as_expected_or_is_a_known_gap() {
    let mut known: BTreeMap<&str, &str> = KNOWN_GAPS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_once(": ").expect("an id and its faults"))
        .collect();
    let judge = Judge::new(WordRules::new());
    let mut changes = Vec::new();
    for (file, lines) in MAILS {
        for sample in sample::read_all(lines).unwrap_or_else(|error| panic!("{file}, {error}")) {
            let judged = judge.judge(&sample);
            let faults: Vec<_> = verdict::faults(&sample, &judged)
                .into_iter()
                .map(Fault::name)
                .collect();
            let found = faults.join(" ");
            let expected = known.remove(sample.id.as_str()).unwrap_or_default();
            if found != expected {
                changes.push(format!(
                    "{} \"{}\": found [{found}], known [{expected}], placed {:?} by {:?}; {}",
                    sample.id,
                    sample.subject,
                    judged.placement.place,
                    judged.placement.reasons,
                    sample.why,
                ));
            }
        }
    }
    changes.extend(known.keys().map(|id| format!("{id}: no such mail")));
    assert!(changes.is_empty(), "{}", changes.join("\n"));
}
