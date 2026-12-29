//! What a second reader may do with a mail, and what it may not.

use letter_attention::{
    Act, AlertCause, AlertSort, CaseState, Look, Place, ReasonValue, Rule, SecondOpinion, Standing,
    Target,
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
struct Alarmed(f32);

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
            weight: self.0,
            source,
        })
    }
}

fn world() -> World {
    world_with(1.0)
}

fn world_with(weight: f32) -> World {
    let world = World::new().with_reader(Alarmed(weight));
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

/// "Come at once" in words no list has, from somebody the user writes to.
#[test]
fn what_it_is_very_sure_of_does_not_wait_when_a_friend_writes() {
    let sort_of = |world: &World, mail: &Mail| {
        let placement = world.deliver(mail);
        assert_eq!(placement.place, Place::Unclear);
        let alert = placement.alert.expect("the user hears of it");
        (alert.sort, alert.cause)
    };
    let mail = Mail::new(MIRA, hour(0), "Home", FLOOD);
    let world = world_with(2.0);
    let guess = (AlertSort::Collected, AlertCause::Guess);
    assert_eq!(sort_of(&world, &mail), guess);

    let list = Mail::new(MIRA, hour(1), "Issue 3", FLOOD).bulk();
    let line = (AlertSort::Digest, AlertCause::Other);
    assert_eq!(sort_of(&world, &list), line);
    world.knows(HOST, Standing::Proven, KNOWN);
    let notice = Mail::new(HOST, hour(2), "Cellar", "It is full of water.");
    assert_ne!(sort_of(&world, &notice).1, AlertCause::Guess);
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

/// "I want to see his mail" does not say that nothing in it can matter. Of a
/// newsletter it says so for all that is like the issues the user saw.
#[test]
fn it_still_reads_senders_whose_mail_shall_stay_visible() {
    let world = world();
    let list = |hours, text| Mail::new(MIRA, hour(hours), "Issue 3", text).bulk();
    let known = "The choir sang, and there was soup.";
    world.deliver(&list(-1, known));
    let stay = Target::Sender(MIRA.into());
    world.decide(hour(0), Act::StayVisible, stay);
    let mail = Mail::new(MIRA, hour(1), "Home", FLOOD);
    assert_eq!(world.deliver(&mail).place, Place::Unclear);

    assert_eq!(world.deliver(&list(2, known)).place, Place::Ordinary);
    assert_eq!(world.deliver(&list(3, FLOOD)).place, Place::Unclear);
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
        let world = World::new().with_reader(Alarmed(1.0));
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

/// A newsletter tells the same of somebody else each time, until it is about
/// the reader.
#[test]
fn news_for_the_reader_in_the_frame_of_a_newsletter_needs_less() {
    const VILLAGE: &str = "letter@village.example";
    // The second reader hardly noticed anything.
    let place_of = |news: &str| {
        let world = World::new().with_reader(Alarmed(-1.0));
        world.knows(VILLAGE, Standing::Proven, KNOWN);
        let issue = |number: i64, news: &str| {
            let text = format!(
                "Dear neighbours and friends,\n\nHere is what happened this week.\n\n{news}\n\n\
                 Notes from the lane is written by volunteers."
            );
            let subject = format!("Notes from the lane, issue {number}");
            world.deliver(&Mail::new(VILLAGE, hour(number * 51), &subject, &text).bulk())
        };
        let names = [
            "Anna", "Olga", "Peter", "Simon", "Clara", "Martin", "Helen", "Victor",
        ];
        for (number, name) in (1..).zip(names) {
            let news = format!("The garden of {name} goes to another family in February.");
            issue(number, &news);
        }
        issue(9, news).place
    };
    let others = "The garden of Laura goes to another family in February.";
    assert_eq!(place_of(others), Place::Ordinary);
    let mine = "Your garden goes to another family in February.";
    assert_eq!(place_of(mine), Place::Unclear);
}

/// Whoever let an issue of a newsletter pass knows nothing of what the next one
/// says to him between two of its usual stories.
#[test]
fn a_newsletter_that_stays_visible_may_still_have_news_for_the_reader() {
    const CLUB: &str = "letter@allotment.example";
    const HEDGEHOG: &str = "The hedgehog has moved into the compost behind plot 7.";
    const SWAP: &str = "Seed swap is every first Saturday, coffee is on the house.";
    const PAINT: &str = "We painted the water butt green at last.";
    const FRUIT: &str = "The blackcurrants by the shed are for everybody.";
    const ROBIN: &str = "The robin nested in the old kettle again.";
    const PUMPKIN: &str = "Tom's pumpkin weighed as much as his dog.";
    const PLOT: &str = "Your plot goes to the Miller family from spring.";
    const NAME: &str = "Your name is no longer on our list of members.";
    let world = World::new().with_reader(Alarmed(-1.0));
    world.knows(CLUB, Standing::Proven, KNOWN);
    let issues: [&[&str]; 11] = [
        &[HEDGEHOG, SWAP, PAINT],
        &[SWAP, FRUIT, ROBIN],
        &[PUMPKIN, ROBIN, HEDGEHOG],
        &[FRUIT, SWAP],
        &[PAINT, FRUIT, PUMPKIN],
        &[ROBIN, FRUIT],
        &[HEDGEHOG, PUMPKIN, PAINT],
        &[SWAP, PAINT, ROBIN],
        &[PUMPKIN, PLOT, HEDGEHOG],
        &[FRUIT, PUMPKIN, SWAP],
        &[PAINT, NAME, PUMPKIN],
    ];
    let mut place = Place::Ordinary;
    for (number, stories) in (0..).zip(issues) {
        let text = format!(
            "Hello gardeners,\n\n{}\n\nSee you at the gate,\nthe committee.",
            stories.join("\n\n")
        );
        let mail = Mail::new(CLUB, hour(number * 108), "Allotment news", &text).bulk();
        place = world.deliver(&mail).place;
        world.decide(mail.at, Act::StayVisible, world.text(&mail));
    }
    assert_eq!(place, Place::Unclear);
}
