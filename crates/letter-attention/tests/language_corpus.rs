//! Recall and false alarms of the word rules on invented mail.
//!
//! `cargo test -p letter-attention --test language_corpus -- --nocapture`
//! prints the figures and every mistake.
//!
//! The mail was written in three rounds: `en.txt` before the word lists,
//! `unseen_en.txt` after them, `fresh_en.txt` after they were corrected with
//! the second round. Read for the first time, the second and third round gave
//! 87 % and 88 % of the urgent mail, and 4 % and 3 % false alarms. That is what
//! to expect of new wordings; the limits below only keep what was learned.
//!
//! A reviewer added two rounds. `review_en.txt`, written to find gaps, gave
//! 77 % (94 of 122) and 9 % false alarms (7 of 76) at first reading;
//! `fifth_en.txt`, written after those corrections, 93 % (71 of 76) and 14 %
//! (6 of 44, the same notice of a finished backup in each language).

mod language_support;

use language_support::{
    corpus::{Sample, labels, samples},
    plain, read,
    score::Score,
    sections,
};
use letter_attention::Language;
use letter_core::{Address, Alternative, AlternativeKind, MessageContent, SectionKind};

const CORPUS: [(&str, [&str; 5]); 4] = [
    (
        "en",
        [
            include_str!("corpus/en.txt"),
            include_str!("corpus/unseen_en.txt"),
            include_str!("corpus/fresh_en.txt"),
            include_str!("corpus/review_en.txt"),
            include_str!("corpus/fifth_en.txt"),
        ],
    ),
    (
        "ru",
        [
            include_str!("corpus/ru.txt"),
            include_str!("corpus/unseen_ru.txt"),
            include_str!("corpus/fresh_ru.txt"),
            include_str!("corpus/review_ru.txt"),
            include_str!("corpus/fifth_ru.txt"),
        ],
    ),
    (
        "uk",
        [
            include_str!("corpus/uk.txt"),
            include_str!("corpus/unseen_uk.txt"),
            include_str!("corpus/fresh_uk.txt"),
            include_str!("corpus/review_uk.txt"),
            include_str!("corpus/fifth_uk.txt"),
        ],
    ),
    (
        "cs",
        [
            include_str!("corpus/cs.txt"),
            include_str!("corpus/unseen_cs.txt"),
            include_str!("corpus/fresh_cs.txt"),
            include_str!("corpus/review_cs.txt"),
            include_str!("corpus/fifth_cs.txt"),
        ],
    ),
];

/// Reads the whole corpus of each language in one shape.
fn measure(shape: impl Fn(&Sample) -> MessageContent) -> Vec<(&'static str, Score)> {
    let measured = CORPUS.map(|(language, rounds)| {
        let mut score = Score::default();
        for sample in rounds.into_iter().flat_map(samples) {
            score.add(&sample, &labels(&read(shape(&sample))));
        }
        println!("{language}: {score}");
        for mistake in &score.mistakes {
            println!("  {mistake}");
        }
        (language, score)
    });
    measured.into()
}

#[track_caller]
fn expect(measured: &[(&str, Score)], recall: f64, false_alarms: f64) {
    for (language, score) in measured {
        assert!(score.urgent.recall() >= recall, "{language}: {score}");
        for group in ["loss", "date", "ask"] {
            assert!(score.recall(group) >= recall, "{language} {group}: {score}");
        }
        assert!(
            score.false_alarm_rate() <= false_alarms,
            "{language}: {score}"
        );
    }
}

#[test]
fn known_wordings_are_understood() {
    let measured = measure(|sample| plain(&sample.subject, &sample.text));
    expect(&measured, 0.98, 0.01);
    for (language, score) in &measured {
        for group in ["question", "automatic", "other"] {
            assert!(score.recall(group) >= 0.95, "{language} {group}: {score}");
        }
    }
}

#[test]
fn the_language_is_recognised_even_in_short_mail() {
    let languages = [
        Language::English,
        Language::Russian,
        Language::Ukrainian,
        Language::Czech,
    ];
    for ((name, rounds), language) in CORPUS.into_iter().zip(languages) {
        let found: Vec<_> = rounds
            .into_iter()
            .flat_map(samples)
            .map(|sample| read(plain(&sample.subject, &sample.text)).language)
            .collect();
        let count = |wanted| found.iter().filter(|found| **found == wanted).count();
        let (right, unknown) = (count(Some(language)), count(None));
        println!(
            "{name}: {right} right, {unknown} unknown of {}",
            found.len()
        );
        assert!(right * 100 >= found.len() * 88, "{name}: {right} right");
        assert!(
            found.len() - right - unknown <= 1,
            "{name}: taken for another language"
        );
    }
}

const FOOTER: &str = "\n\nHost Nord s.r.o., Example Street 1, Prague\nNeed help? Visit our \
    help centre. You receive this message because you are a customer.\n\nThis message is \
    confidential and intended only for the addressee. If you received it in error, please \
    delete it immediately.";

#[test]
fn footers_and_wrapped_lines_change_nothing() {
    let measured = measure(|sample| {
        let text = wrap(&sample.text) + FOOTER;
        let html = Alternative::whole(AlternativeKind::Html, sample.text.clone());
        let mut content = plain(&sample.subject, &text);
        content.from = vec![Address::new("Host Nord", "no-reply@host.example")];
        content.alternatives.push(html);
        content
    });
    expect(&measured, 0.97, 0.02);
}

#[test]
fn capitals_and_missing_accents_are_read() {
    let capitals =
        measure(|sample| plain(&sample.subject.to_uppercase(), &sample.text.to_uppercase()));
    expect(&capitals, 0.93, 0.03);
    let plain_letters = measure(|sample| {
        plain(
            &without_accents(&sample.subject),
            &without_accents(&sample.text),
        )
    });
    expect(&plain_letters, 0.97, 0.02);
}

#[test]
fn a_forwarded_mail_counts_and_a_quoted_one_does_not() {
    let forwarded = measure(|sample| {
        let parts = [
            (SectionKind::Newest, "FYI\n"),
            (SectionKind::Forwarded, &*sample.text),
        ];
        sections(&sample.subject, &parts)
    });
    expect(&forwarded, 0.97, 0.02);
    let quoted = CORPUS
        .iter()
        .flat_map(|(_, rounds)| rounds.iter().flat_map(|file| samples(file)));
    for sample in quoted {
        let parts = [
            (SectionKind::Newest, "Hello Anna\n"),
            (SectionKind::Quoted, &*sample.text),
        ];
        let facts = read(sections("Hello", &parts));
        assert!(
            labels(&facts).is_empty(),
            "{:?}: {}",
            labels(&facts),
            sample.text
        );
    }
}

fn wrap(text: &str) -> String {
    let mut wrapped = String::new();
    for line in text.lines() {
        let mut width = 0;
        for word in line.split(' ') {
            if width + word.chars().count() > 72 {
                wrapped.push('\n');
                width = 0;
            } else if width > 0 {
                wrapped.push(' ');
            }
            wrapped.push_str(word);
            width += word.chars().count() + 1;
        }
        wrapped.push('\n');
    }
    wrapped
}

fn without_accents(text: &str) -> String {
    let from = "áčďéěíňóřšťúůýžÁČĎÉĚÍŇÓŘŠŤÚŮÝŽёЁ".chars();
    let to = "acdeeinorstuuyzACDEEINORSTUUYZеЕ".chars();
    let table: std::collections::HashMap<char, char> = from.zip(to).collect();
    text.chars()
        .map(|sign| *table.get(&sign).unwrap_or(&sign))
        .collect()
}
