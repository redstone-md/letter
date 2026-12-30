//! Long, hostile and empty mail.

mod language_support;

use std::time::{Duration, Instant};

use language_support::{deadlines, plain, read, sections};
use letter_attention::{Loss, TextFacts, What, WordRules};
use letter_core::{Alternative, AlternativeKind, MessageContent, SectionKind};

/// Half a second in the program. Without optimisation the same work takes many
/// times longer.
const LONGEST: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(5)
} else {
    Duration::from_millis(500)
};

fn has_loss(facts: &TextFacts) -> bool {
    facts
        .findings
        .iter()
        .any(|found| matches!(found.what, What::Loss(_)))
}

fn losses(text: &str) -> Vec<What> {
    let found = read(plain("Info", text)).findings.into_iter();
    let found = found.map(|found| found.what);
    found.filter(|what| matches!(what, What::Loss(_))).collect()
}

#[test]
fn the_middle_of_a_long_text_is_left_out_and_reported() {
    let filler = "Nothing to see here, just words that fill the page.\n\n";
    let demand = "Your server will be suspended.\n\n";
    let long = |before: usize, after: usize| {
        plain(
            "Report",
            &[filler.repeat(before), demand.into(), filler.repeat(after)].concat(),
        )
    };
    assert!(has_loss(&read(long(10, 400))));
    assert!(has_loss(&read(long(400, 10))));
    assert!(!has_loss(&read(long(250, 250))));
    assert!(WordRules::leaves_a_middle(&long(250, 250)));
    assert!(!WordRules::leaves_a_middle(&long(20, 20)));
    let forwarded = |own: &str| {
        let parts = [
            (SectionKind::Newest, own),
            (SectionKind::Forwarded, &*filler.repeat(500)),
        ];
        WordRules::leaves_a_middle(&sections("Fwd: Report", &parts))
    };
    assert!(forwarded("FYI\n"));
    assert!(!forwarded(&filler.repeat(5)));
}

/// Mail is written by strangers: nothing in it may stop or slow the program.
#[test]
fn hostile_text_neither_panics_nor_takes_long() {
    read(plain("", "The word lists are ready now."));
    let texts = [
        ".".repeat(100_000),
        "?!".repeat(50_000),
        "a".repeat(100_000),
        "x@".repeat(50_000),
        "1.".repeat(50_000),
        "24 24 24 hours days ".repeat(5_000),
        "please reply by within before until ".repeat(3_000),
        "ваш сервер не будет не будет ".repeat(3_000),
        "если вы не ".repeat(5_000),
        "\u{200b}\u{ad}\u{301}".repeat(20_000),
        "и\u{306}🦀ß\u{0}\r\n".repeat(10_000),
        "by 99.99.9999 99:99 31.02.0000 4294967296 days ".repeat(2_000),
        "ticket not closed ".repeat(3_000),
        "ваш сервер заблокирован, если ".repeat(3_000),
        "by 9:00-9:00-9:00 noon 1,5 ".repeat(3_000),
        "[](<>)\"'«»".repeat(10_000),
        "port ".repeat(20_000),
        "your server ".repeat(8_000),
        "server je do ".repeat(8_000),
    ];
    for text in texts {
        let mut content = plain(&text, &text);
        let html = Alternative::whole(AlternativeKind::Html, text.clone());
        content.alternatives.push(html);
        let started = Instant::now();
        let facts = read(content);
        let taken = started.elapsed();
        let start: String = text.chars().take(20).collect();
        assert!(taken < LONGEST, "{start:?} took {taken:?}");
        assert!(facts.findings.len() <= 400, "{start:?}");
    }
}

#[test]
fn signs_that_nobody_sees_hide_no_word() {
    let text = "Your account will be suspended because the invoice is overdue.";
    let expected = losses(text);
    assert_eq!(expected.len(), 2);
    for sign in [
        '\u{ad}', '\u{200f}', '\u{202e}', '\u{2066}', '\u{61c}', '\u{fe0f}',
    ] {
        let signs = text.chars().flat_map(|letter| {
            let more = letter.is_alphabetic().then_some(sign);
            std::iter::once(letter).chain(more)
        });
        assert_eq!(losses(&signs.collect::<String>()), expected, "{sign:?}");
    }
}

/// Single letters are words in Welsh, and no Welsh pack understands these.
#[test]
fn a_mail_spelled_out_in_single_letters_is_not_understood() {
    let text = "I h r  K o n t o  w i r d  a m  F r e i t a g  g e s p e r r t .";
    assert_eq!(read(plain("Info", text)).language, None);
}

#[test]
fn an_empty_mail_says_nothing() {
    let facts = read(MessageContent::default());
    assert!(facts.findings.is_empty() && facts.automatic.is_none());
}

/// A digest with hundreds of ticket numbers and one loss at its end, and
/// another loss that only the HTML text holds.
#[test]
fn many_findings_do_not_push_out_the_loss() {
    let digest = "Ticket #AB-4711 is open?\n\n".repeat(230);
    let mut content = plain(
        "Digest",
        &(digest + "Your server will be suspended within 24 hours."),
    );
    let html = Alternative::whole(AlternativeKind::Html, "Your account was closed.");
    content.alternatives.push(html);
    let facts = read(content);
    assert_eq!(facts.findings.len(), 400);
    for wanted in [Loss::Suspended, Loss::Closed] {
        assert!(
            facts
                .findings
                .iter()
                .any(|found| found.what == What::Loss(wanted)),
            "{wanted:?}"
        );
    }
    assert_eq!(deadlines(&facts).len(), 1);
}
