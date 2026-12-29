//! What a second reader may do with a mail, and what it may not.

use letter_attention::{
    Act, AlertSort, CaseState, Look, Place, ReasonValue, Rule, SecondOpinion, Standing, Target,
};
use letter_core::{MessageContent, SourceRange, TextPart};

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, KNOWN, World, raises, says},
};

const MIRA: &str = "mira@freemail.example";
const FLOOD: &str = "The cellar is full of water.";

const NOTICE: &str = "Unlawful use of this message may lead to prosecution.";

/// Finds every mail important that has something new, and points at its text.
struct Alarmed;

impl SecondOpinion for Alarmed {
    fn look(&self, content: &MessageContent, known: &[String]) -> Option<Look> {
        if known.iter().any(|sentence| sentence == NOTICE) {
            return None;
        }
        let source = SourceRange {
            part: TextPart::Plain,
            start: 0,
            end: content.alternatives.first()?.text.len(),
        };
        Some(Look {
            weight: 1.0,
            source,
        })
    }
}

fn world() -> World {
    let world = World::new().with_reader(Alarmed);
    world.knows(MIRA, Standing::Proven, FRIEND);
    world
}

#[test]
fn it_brings_ordinary_mail_into_sight_and_says_why() {
    let mail = Mail::new(MIRA, hour(0), "Home", FLOOD);
    let alone = World::new();
    alone.knows(MIRA, Standing::Proven, FRIEND);
    assert_eq!(alone.deliver(&mail).place, Place::Ordinary);

    let placement = world().deliver(&mail);
    assert_eq!(placement.place, Place::Unclear);
    let alert = placement.alert.as_ref().expect("a line in the digest");
    assert_eq!(alert.sort, AlertSort::Digest, "a guess interrupts nobody");
    let sentence = ReasonValue::Quote(FLOOD.into());
    assert!(says(&placement.reasons, Rule::SecondOpinion, &sentence));
}

#[test]
fn it_leaves_the_decisions_of_the_user_alone() {
    for (act, place) in [
        (Act::StayVisible, Place::Ordinary),
        (Act::Spam, Place::Spam),
    ] {
        let world = world();
        let mail = Mail::new(MIRA, hour(0), "Home", FLOOD);
        world.deliver(&mail);
        world.decide(hour(1), act, world.text(&mail));

        let again = world.deliver(&Mail::new(MIRA, hour(2), "Home", FLOOD));
        assert_eq!(again.place, place);
        assert!(!raises(&again, Rule::SecondOpinion));
    }
}

/// "I want to see his mail" does not say that nothing in it can matter.
#[test]
fn it_still_reads_senders_whose_mail_shall_stay_visible() {
    let world = world();
    let stay = Target::Sender(MIRA.into());
    world.decide(hour(0), Act::StayVisible, stay);
    let mail = Mail::new(MIRA, hour(1), "Home", FLOOD);
    assert_eq!(world.deliver(&mail).place, Place::Unclear);

    let list = Mail::new(MIRA, hour(2), "Issue 3", FLOOD).bulk();
    assert_eq!(world.deliver(&list).place, Place::Ordinary);
}

#[test]
fn what_a_sender_writes_each_time_soon_weighs_less() {
    let world = world();
    let news = ["The soup was good.", "We painted the fence.", "Bye."];
    let places = news.iter().zip(1..).map(|(news, hours)| {
        let text = format!("{news}\n\n{NOTICE}");
        world
            .deliver(&Mail::new(MIRA, hour(hours), news, &text))
            .place
    });
    let places: Vec<_> = places.collect();
    assert_eq!(places, [Place::Unclear, Place::Unclear, Place::Ordinary]);
}

/// Five different notices show that a sixth comes, not that it does not matter.
/// One notice that is always the same says nothing new.
#[test]
fn a_sender_with_a_new_text_each_time_is_read_like_one_without_a_habit() {
    const SCHOOL: &str = "office@school.example";
    let notices = [
        "The pupils of the third class visit the museum of glass.",
        "Our choir sings in the yard before the holidays begin.",
        "The library got forty new books from a kind family.",
        "Warm socks found under the bench wait at the door.",
        "Our football team came home with the silver cup.",
        "Parents painted the fence around the garden in green.",
    ];
    let last_place = |texts: &[&str]| {
        let world = World::new().with_reader(Alarmed);
        world.knows(SCHOOL, Standing::Proven, KNOWN);
        let days = (1..).map(|day| hour(day * 24)).zip(texts);
        let placed = days.map(|(at, text)| world.deliver(&Mail::new(SCHOOL, at, "News", text)));
        placed.last().expect("there are texts").place
    };
    assert_eq!(last_place(&notices), Place::Unclear);
    assert_eq!(last_place(&[notices[0]; 6]), Place::Ordinary);
}

/// Mail that needs the user keeps its alert, and a closed case stays closed.
#[test]
fn it_changes_neither_alerts_nor_cases() {
    let world = world();
    let threat = "Please send us a statement within 24 hours or it will be locked.";
    let ticket = Mail::new(HOST, hour(0), "Complaint NN-417", threat);
    let placement = world.deliver(&ticket);
    assert_eq!(placement.place, Place::NeedsMe);
    assert!(placement.alert.is_some());
    assert!(!raises(&placement, Rule::SecondOpinion));

    let end = Mail::new(HOST, hour(5), "Complaint NN-417", "It has been closed.");
    let placement = world.deliver(&end);
    assert_eq!(world.case_of(&ticket).state, CaseState::Done);
    assert!(!raises(&placement, Rule::SecondOpinion));
}
