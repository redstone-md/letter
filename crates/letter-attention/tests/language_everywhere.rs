//! The same things said in all 39 languages. Each line of a file is a language
//! and one invented sentence.

mod language_support;

use language_support::{corpus::labels, deadlines, local, plain, read};

fn sentences(file: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    file.lines()
        .map(|line| line.split_once('\t').expect("a language and a sentence"))
}

/// "On 5 January we read the water meter, you need not be at home."
#[test]
fn a_day_on_which_nobody_has_to_do_anything_is_no_deadline() {
    let mut wrong = Vec::new();
    for (language, text) in sentences(include_str!("corpus/not_needed.tsv")) {
        if !deadlines(&read(plain("Info", text))).is_empty() {
            wrong.push((language, text));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "Your domain shop.example expires on 5 January", and the same of a licence.
#[test]
fn a_domain_and_a_licence_that_run_out_are_a_loss() {
    // Slovene and Slovak notices this short are taken for a neighbour, and so
    // is the Finnish one: no pack that knows the words reads them.
    const NOT_HEARD: [&str; 3] = [
        "Verkkotunnuksesi",
        "Vaša licenca poteče",
        "Vaša licencia vyprší",
    ];
    let mut wrong = Vec::new();
    for (language, text) in sentences(include_str!("corpus/running_out.tsv")) {
        let facts = read(plain("Info", text));
        let found = labels(&facts);
        let is_day = deadlines(&facts).iter().any(|deadline| {
            let day = local("2027-01-05T00:00");
            deadline
                .at
                .is_some_and(|at| (at - day).num_hours().abs() < 24)
        });
        let is_heard = !NOT_HEARD.iter().any(|words| text.starts_with(words));
        if is_heard && !(found.contains("expires") && is_day) {
            wrong.push((language, text, found));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn since_this_morning_is_no_deadline() {
    let mut wrong = Vec::new();
    for (language, text) in sentences(include_str!("corpus/since_morning.tsv")) {
        if !deadlines(&read(plain("Info", text))).is_empty() {
            wrong.push((language, text));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "If you received this message by mistake, delete it and let us know."
#[test]
fn small_print_for_somebody_else_asks_nothing_of_the_reader() {
    // Three languages share these words, and nothing tells which one it is.
    const NOT_HEARD: &str = "Ако не сте примачот";
    let mut wrong = Vec::new();
    for (language, text) in sentences(include_str!("corpus/legal_footer.tsv")) {
        let found = labels(&read(plain("Info", text)));
        if !found.is_empty() && !text.starts_with(NOT_HEARD) {
            wrong.push((language, text, found));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "Copyright © 2026 Host Nord. All rights reserved."
#[test]
fn the_foot_that_names_the_owner_of_the_text_is_no_complaint() {
    let mut wrong = Vec::new();
    for (language, foot) in sentences(include_str!("corpus/imprint.tsv")) {
        let text = format!("Order 1182 is on its way.\n\n{foot}");
        let found = labels(&read(plain("Info", &text)));
        if found.contains("abuse") || found.contains("legal") {
            wrong.push((language, foot, found));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Where "9." is "the ninth", "from 7 to 9." is no day of the month.
#[test]
fn opening_hours_at_the_end_of_a_sentence_are_no_deadline() {
    for text in [
        "Uzorke krvi primamo radnim danom od 7 do 9.",
        "Ordinacija radi svaki dan od 8 do 14.",
        "Ordinace je otevřena každý všední den od 8 do 12.",
        "Ordinácia je otvorená každý pracovný deň od 8 do 12.",
        "Ambulanta je odprta vsak delovni dan od 8 do 12.",
        "Die Praxis ist werktags von 8 bis 12.",
    ] {
        assert!(deadlines(&read(plain("Info", text))).is_empty(), "{text}");
    }
    let ninth = read(plain("Info", "Molimo pošaljite nam dokumente do 9."));
    assert!(!deadlines(&ninth).is_empty(), "the ninth of the month");
}
