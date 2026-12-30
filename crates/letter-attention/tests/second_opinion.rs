//! The small reader through its public interface. All mail is invented.

use letter_attention::{Look, SecondOpinion, SmallReader};
use letter_core::{Alternative, AlternativeKind, MessageContent};

fn mail(subject: &str, text: &str) -> MessageContent {
    MessageContent {
        subject: subject.to_owned(),
        alternatives: vec![Alternative::whole(AlternativeKind::Plain, text)],
        ..MessageContent::default()
    }
}

fn look(subject: &str, text: &str) -> Look {
    let look = SmallReader::new().look(&mail(subject, text), &[]);
    look.expect("there are words to read")
}

/// No list of Letter has these words, and the last two languages have no lists
/// at all.
#[test]
fn it_finds_trouble_above_small_talk_in_many_languages() {
    let pairs = [
        (
            "The cellar is under water and the boxes with your papers are in it.",
            "The soup was lovely and the children painted the fence.",
        ),
        (
            "Подвал залило, твои коробки с документами стоят в воде.",
            "Суп был вкусный, а дети покрасили забор.",
        ),
        (
            "Kjelleren står under vann, og papirene dine ligger der nede.",
            "Suppen var god, og barna malte gjerdet.",
        ),
        (
            "Bodrumu su bastı, evraklarının olduğu kutular suyun içinde.",
            "Çorba çok güzeldi, çocuklar çiti boyadı.",
        ),
    ];
    for (trouble, talk) in pairs {
        let (trouble, talk) = (look("", trouble), look("", talk));
        assert!(trouble.weight > talk.weight, "{trouble:?} {talk:?}");
    }
}

/// The words have to be cut as the training program cut them, or the numbers
/// mean nothing. It gave these weights; new numbers need new ones.
#[test]
fn it_weighs_as_the_training_program_does() {
    let known = [
        (
            "Invoice 12",
            "You paid 1.240,00 € twice, didn't you?",
            -0.207_523,
        ),
        (
            "Срок 31.12.2026",
            "Сервер web-1 не отвечает, см. https://status.example/7",
            0.582_324,
        ),
        ("お知らせ", "Τα στοιχεία: 98 % ΟΚ!", -2.370_948),
    ];
    for (subject, text, weight) in known {
        let found = look(subject, text).weight;
        assert!((found - weight).abs() < 0.001, "{text}: {found}");
    }
}

const NEWS: &str = "Dad fell down the stairs and is in hospital.";
const LEGAL: &str = "This message is confidential. If you received it by mistake, delete it at \
                     once. Unlawful use may lead to prosecution.";

/// Kind words around the news do not take it back.
#[test]
fn small_talk_does_not_hide_the_news() {
    let talk = "The soup was lovely. The children painted the fence. We walked along the river. \
                See you soon, many hugs!";
    let hidden = look("Greetings", &format!("{talk} {NEWS} {talk}")).weight;
    let quiet = look("Greetings", talk).weight;
    assert!(hidden > 0.0 && hidden > quiet, "{hidden} {quiet}");
}

/// What the sender always writes speaks less than what he writes today.
#[test]
fn known_sentences_weigh_less_and_new_ones_stay() {
    let known: Vec<String> = LEGAL
        .split_inclusive(". ")
        .map(|sentence| sentence.trim().to_owned())
        .collect();
    let weigh = |text: &str, known: &[String]| {
        let look = SmallReader::new().look(&mail("Greetings", text), known);
        look.map_or(f32::NEG_INFINITY, |look| look.weight)
    };
    let usual = format!("The soup was lovely. {LEGAL}");
    assert!(weigh(&usual, &known) < weigh(&usual, &[]));
    assert!(weigh(&format!("{NEWS} {LEGAL}"), &known) > 0.0);
}

#[test]
fn a_few_words_are_enough_in_an_emergency() {
    for text in ["Call me now, there is a fire", "Мама в больнице"] {
        let found = look("", text).weight;
        assert!(found > 0.0, "{text}: {found}");
    }
}

#[test]
fn it_points_at_the_sentence_that_weighs_most() {
    let text = "Hello from the coast. The soup was lovely. Dad fell down the stairs and is in \
                hospital. Many greetings, Mira";
    let source = look("Holiday", text).source;
    assert!(text[source.start..source.end].contains("hospital"));
}

#[test]
fn it_survives_hostile_text_and_damaged_numbers() {
    let long = "а".repeat(3_000_000);
    let many = "9\u{301}'?\u{0}%€ ".repeat(300_000);
    for text in ["", " \n ", "\u{feff}", &long, &many] {
        if let Some(look) = SmallReader::new().look(&mail("", text), &[]) {
            assert!(look.weight.is_finite());
        }
    }
    for bytes in [
        &b""[..],
        b"LETTER-1",
        b"LETTER-2",
        b"LETTER-2\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff",
    ] {
        assert!(SmallReader::from_bytes(bytes).is_err());
    }
}

#[test]
fn it_quotes_no_imprint_and_reads_the_same_after_a_rest() {
    let text = "The cellar is under water.\n\n(c) Staynest B.V.";
    let before = look("", text);
    letter_attention::rest();
    assert_eq!(look("", text), before);
    assert_eq!(before.source.start, 0, "{before:?}");
    assert!(
        SmallReader::new()
            .look(&mail("", "\u{a9} 2026 Staynest"), &[])
            .is_none()
    );
    let behind = "\u{a9} Staynest. The cellar is under water.";
    assert_ne!(look("", behind).source.start, 0, "it hides nothing");
}
