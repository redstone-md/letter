//! Mail in a language whose words may not judge alone, and what lets it pass.

use letter_attention::{
    Act, Look, Place, Placement, Rule, SecondOpinion, Standing, Target, UnclearGroup,
};
use letter_core::{MessageContent, SourceRange, TextPart};

use crate::{
    mail::{Mail, hour},
    world::{FRIEND, KNOWN, World, raises},
};

const MIRA: &str = "mira@freemail.example";
const BANK: &str = "noreply@bank.example";
const USUAL: &str = "Ihr Auszug ist da.\nDie Belege liegen im Archiv.";

/// Finds the same in every mail.
struct Reader(f32);

impl SecondOpinion for Reader {
    fn look(&self, _: &MessageContent, _: &[String]) -> Option<Look> {
        let source = SourceRange {
            part: TextPart::Subject,
            start: 0,
            end: 1,
        };
        Some(Look {
            weight: self.0,
            source,
        })
    }
}

fn world(weight: f32) -> World {
    let world = World::new().with_reader(Reader(weight));
    world.knows(MIRA, Standing::Proven, FRIEND);
    world.knows(BANK, Standing::Proven, KNOWN);
    world
}

/// Mails of the bank, so many hours apart.
fn mails(texts: &[&str], apart: i64) -> Vec<Mail> {
    let times = (1..).map(|at| hour(at * apart));
    let mails = times.zip(texts);
    mails
        .map(|(at, text)| Mail::new(BANK, at, "Nachricht", text))
        .collect()
}

/// Where the last of these mails stands; one came each week.
fn last(world: &World, texts: &[&str]) -> Placement {
    let mails = mails(texts, 24 * 7);
    let (last, others) = mails.split_last().expect("there are texts");
    for mail in others {
        world.deliver(mail);
    }
    world.deliver(last)
}

fn place(texts: &[&str]) -> Place {
    last(&world(-1.0), texts).place
}

#[test]
fn a_notice_passes_when_its_sender_wrote_the_same_three_times_before() {
    let calm = last(&world(-1.0), &[USUAL; 4]);
    assert_eq!(calm.place, Place::Ordinary);
    assert!(raises(&calm, Rule::UsualText));

    assert_eq!(place(&[USUAL; 3]), Place::Unclear, "twice is chance");
    let doubted = last(&world(0.5), &[USUAL; 4]);
    assert_eq!(doubted.place, Place::Unclear, "the reader objects");

    let storm = world(-1.0);
    for mail in mails(&[USUAL; 8], 1) {
        let placed = storm.deliver(&mail).place;
        assert_eq!(placed, Place::Unclear, "an alarm rings all day");
    }
}

/// The sensor in the cellar says the same words the second time.
#[test]
fn a_notice_the_user_acted_on_never_becomes_usual() {
    let world = world(-1.0);
    let mails = mails(&[USUAL; 6], 24 * 7);
    let (first, others) = mails.split_first().expect("mails");
    world.deliver(first);
    world.decide(first.at, Act::NeedsMe, Target::Mail(first.key()));
    for mail in others {
        assert_eq!(world.deliver(mail).place, Place::Unclear);
    }
}

#[test]
fn whatever_is_new_in_a_notice_is_news() {
    let with = |line: &str| format!("{USUAL}\n{line}");
    let names = [
        "Tim Kern",
        "Lea Voss",
        "Jan Adler",
        "Eva Brandt",
        "Mia Berg",
    ]
    .map(with);
    assert_eq!(place(&names.each_ref().map(String::as_str)), Place::Unclear);

    let shorter = "Ihr Auszug ist da.";
    let texts = [USUAL, USUAL, USUAL, USUAL, shorter];
    assert_eq!(place(&texts), Place::Unclear, "a line is missing");

    // The line differs each time, and three others lack it too.
    let full: Vec<_> = (0..16).map(|at| with(names[at % 5].as_str())).collect();
    let mut texts = [USUAL; 20];
    texts
        .iter_mut()
        .skip(3)
        .zip(&full)
        .for_each(|(at, text)| *at = text);
    assert_eq!(place(&texts), Place::Unclear, "it is seldom so short");

    let (cold, warm) = (with("Truhe ist kalt"), with("Truhe ist warm"));
    let mut texts = [cold.as_str(); 20];
    for at in [3, 7, 12, 19] {
        texts[at] = warm.as_str();
    }
    assert_eq!(place(&texts), Place::Unclear, "it is seldom warm");
}

#[test]
fn a_number_is_usual_only_where_it_was_before() {
    let place = |unit: &str, values: &[&str]| {
        let texts = values
            .iter()
            .map(|value| format!("{USUAL}\nWert: {value} {unit}"));
        let texts: Vec<String> = texts.collect();
        place(&texts.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let sugar = ["5.1", "6.9", "7.4", "5.8", "6.2"];
    let next = |value| [&sugar[..], &[value]].concat();
    assert_eq!(place("mmol", &next("6.0")), Place::Ordinary);
    assert_eq!(place("mmol", &next("2.7")), Place::Unclear);
    assert_eq!(place("EUR", &next("9.3")), Place::Ordinary);
    let few = ["1", "1", "1", "2"];
    assert_eq!(place("Stufe", &few), Place::Unclear);
    let orders = ["10", "11", "13", "14", "17", "18"];
    assert_eq!(place("Stück", &orders), Place::Ordinary, "it counts on");
}

/// Whoever writes "Puls : 72" or puts the value below its name must not hide it.
#[test]
fn a_number_counts_however_it_is_written() {
    for form in [
        "Puls : {}",
        "Puls={}",
        "| Puls | {} |",
        "Puls\n{}",
        "Druck {}/80",
    ] {
        let mail = |value: &str| format!("{USUAL}\n{}", form.replace("{}", value));
        let last_of = |value| {
            let texts = ["112", "114", "113", "112", "114", value].map(mail);
            place(&texts.each_ref().map(String::as_str))
        };
        assert_eq!(last_of("113"), Place::Ordinary, "{form}");
        assert_eq!(last_of("190"), Place::Unclear, "{form}");
    }
}

/// "Stay visible" was said about 72 beats, not about 90, and in another
/// language nobody else can tell that they are too many.
#[test]
fn a_decision_reaches_no_further_than_the_usual_numbers() {
    let world = world(-1.0);
    let mail = |week: i64, value: &str| {
        let text = format!("{USUAL}\nPuls: {value}");
        Mail::new(BANK, hour(week * 24 * 7), "Nachricht", &text)
    };
    for (week, value) in (0..).zip(["70", "74", "71", "73", "72"]) {
        world.deliver(&mail(week, value));
    }
    world.decide(
        hour(5 * 24 * 7),
        Act::StayVisible,
        Target::Sender(BANK.into()),
    );
    assert_eq!(world.deliver(&mail(6, "72")).place, Place::Ordinary);
    assert_eq!(world.deliver(&mail(7, "90")).place, Place::Unclear);
}

/// The reader overlooks one bad sentence among kind ones, and in a language that
/// Letter does not know nobody else would notice.
#[test]
fn neither_people_nor_unknown_languages_pass() {
    let friendly = world(-9.0);
    for week in 1..6 {
        let mail = Mail::new(MIRA, hour(week * 24 * 7), "Hallo", "Ihr habt uns gefehlt.");
        assert_eq!(friendly.deliver(&mail).place, Place::Unclear);
    }
    let deaf = world(-9.0);
    *deaf.words.is_deaf.lock().expect("words") = true;
    assert_eq!(last(&deaf, &[USUAL; 6]).place, Place::Unclear);
}

/// Rows for every ordinary notice would bury the one that matters.
#[test]
fn only_what_somebody_noticed_has_a_line_of_its_own() {
    let texts = [USUAL, USUAL, "Ihr Heft liegt bereit."];
    let group = |weight: f32| last(&world(weight), &texts).group;
    assert_eq!(group(-1.0), Some(UnclearGroup::Unnoticed));
    // "Nothing stood out" would hide that the reader was in doubt.
    assert_eq!(group(0.1), Some(UnclearGroup::Doubted));
    assert!(matches!(group(3.0), Some(UnclearGroup::Text(_))));

    // Nor is that said of what a friend writes.
    let world = world(-1.0);
    let letter = |week: i64, text| Mail::new(MIRA, hour(week * 24 * 7), "Hallo", text);
    world.deliver(&letter(1, "Ihr habt uns gefehlt."));
    let group = world.deliver(&letter(2, "Ihr Vater ist krank.")).group;
    assert_ne!(group, Some(UnclearGroup::Unnoticed));
}

/// Only a number that was there before lets such a mail pass.
#[test]
fn an_account_is_usual_only_when_it_was_there_before() {
    let ending = |digits: &str| format!("{USUAL}\nKonto mit der Endung {digits}");
    let same = [(); 6].map(|()| ending("5520"));
    assert_eq!(place(&same.each_ref().map(String::as_str)), Place::Ordinary);

    let digits = ["5520", "5520", "5520", "5520", "5520", "0913"];
    let other = digits.map(ending);
    assert_eq!(place(&other.each_ref().map(String::as_str)), Place::Unclear);

    let digits = ["4417", "8812", "2207", "7731", "3305", "0913", "6102"];
    let each = digits.map(ending);
    assert_eq!(place(&each.each_ref().map(String::as_str)), Place::Unclear);
}
