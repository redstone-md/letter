//! Mail in a language whose words may not judge alone, and what lets it pass.

use letter_attention::{Language, Look, Place, Placement, Rule, SecondOpinion, Standing};
use letter_core::{MessageContent, SourceRange, TextPart};

use crate::{
    mail::{Mail, hour},
    world::{FRIEND, KNOWN, World, raises},
};

const MIRA: &str = "mira@freemail.example";
const BANK: &str = "noreply@bank.example";
const LETTER: &str = "Ihr Apfelbaum blüht, und wir backen am Sonntag einen Kuchen.";

/// Finds the same in every mail.
struct Reader {
    weight: f32,
    may_clear: bool,
}

impl SecondOpinion for Reader {
    fn look(&self, _: &MessageContent, _: &[String]) -> Option<Look> {
        let source = SourceRange {
            part: TextPart::Subject,
            start: 0,
            end: 1,
        };
        Some(Look {
            weight: self.weight,
            source,
        })
    }

    fn may_clear(&self, _: Language) -> bool {
        self.may_clear
    }
}

fn world(weight: f32, may_clear: bool) -> World {
    let world = World::new().with_reader(Reader { weight, may_clear });
    world.knows(MIRA, Standing::Proven, FRIEND);
    world.knows(BANK, Standing::Proven, KNOWN);
    world
}

/// The last of these mails, one a day.
fn last(world: &World, from: &str, texts: &[&str]) -> Placement {
    let days = (1..).map(|day| hour(day * 24)).zip(texts);
    let placed = days.map(|(at, text)| world.deliver(&Mail::new(from, at, "Nachricht", text)));
    placed.last().expect("there are texts")
}

#[test]
fn people_pass_when_the_reader_is_sure_and_good_enough() {
    let earlier = "Ihr habt uns gefehlt.";
    let calm = last(&world(-2.0, true), MIRA, &[earlier, LETTER]);
    assert_eq!(calm.place, Place::Ordinary);
    assert!(raises(&calm, Rule::NothingSeen));

    for (weight, may_clear) in [(0.0, true), (-2.0, false)] {
        let doubted = last(&world(weight, may_clear), MIRA, &[earlier, LETTER]);
        assert_eq!(doubted.place, Place::Unclear);
    }
    let first = last(&world(-2.0, true), MIRA, &[LETTER]);
    assert_eq!(first.place, Place::Unclear, "nobody knows this sender yet");

    let unproven = world(-2.0, true);
    unproven.knows(MIRA, Standing::NotConfirmed, FRIEND);
    let placement = last(&unproven, MIRA, &[earlier, LETTER]);
    assert_eq!(placement.place, Place::Unclear);
}

#[test]
fn a_notice_passes_when_its_sender_wrote_the_same_before() {
    let usual = "Ihr Auszug ist da.\nStand: 120,50 EUR";
    let again = "Ihr Auszug ist da.\nStand: 131,20 EUR";
    let calm = last(&world(0.0, false), BANK, &[usual, again]);
    assert_eq!(calm.place, Place::Ordinary);
    assert!(raises(&calm, Rule::UsualText));

    let alarming = last(&world(3.0, true), BANK, &[usual, again]);
    assert_eq!(
        alarming.place,
        Place::Unclear,
        "a reminder may repeat itself"
    );
}

/// The reader is wrong too often about what programs write.
#[test]
fn a_new_notice_stays_in_sight_whatever_the_reader_says() {
    let texts = ["Ihr Auszug ist da.", "Ihr Konto wechselt den Besitzer."];
    let placement = last(&world(-9.0, true), BANK, &texts);
    assert_eq!(placement.place, Place::Unclear);
}

/// Another shop stands where each mail had another shop. The state was always
/// the same, so another state is news.
#[test]
fn a_new_name_in_the_frame_is_usual_and_a_new_state_is_not() {
    let notice = |shop: &str, state: &str| {
        format!(
            "Ihr Einkauf mit der Karte.\nLaden: {shop}\nZustand: {state}\n\
             Danke für das Vertrauen.\nDie Belege liegen im Archiv.\nDas Archiv ist immer offen."
        )
    };
    let texts = [
        notice("Rosenhof", "gebucht"),
        notice("Lindenapotheke", "gebucht"),
        notice("Bäckerei Mohn", "gebucht"),
    ];
    let earlier: Vec<_> = texts.iter().map(String::as_str).collect();
    let place = |shop: &str, state: &str| {
        let next = notice(shop, state);
        let texts = [&earlier[..], &[next.as_str()]].concat();
        last(&world(0.0, false), BANK, &texts).place
    };
    assert_eq!(place("Fahrrad Kern", "gebucht"), Place::Ordinary);
    assert_eq!(place("Rosenhof", "gesperrt"), Place::Unclear);

    let shorter = notice("Rosenhof", "gebucht").replace("Zustand: gebucht\n", "");
    let texts = [&earlier[..], &[shorter.as_str()]].concat();
    let placement = last(&world(0.0, false), BANK, &texts);
    assert_eq!(placement.place, Place::Unclear, "a line is missing");
}
