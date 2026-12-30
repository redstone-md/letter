//! Way 2: newsletters are quiet by consent, not by their text.

use letter_attention::{Act, GateAnswer, Look, Place, Proven, ReasonValue, SecondOpinion, Target};
use letter_core::{MessageContent, SourceRange, TextPart};

use crate::world::{Mail, Mailbox, assert_quiet, assert_refused, plain};

const EDITOR: &str = "editor@weekly.example";

fn issue(at: i64, text: &str) -> Mail {
    let subject = "The design weekly: typefaces for small screens";
    Mail::from(EDITOR, at, subject, vec![plain(text)]).newsletter()
}

const TEXT: &str = "Hello, this is the new issue of the design weekly.\n\nThis time we write about \
    typefaces for small screens, and about the history of the grid. The article has many pictures \
    and examples from the last ten years.\n\nHave a nice week.";

/// A lesson that waits is no debt, and nothing of it is the reader's.
#[test]
fn what_a_newsletter_tells_everybody_opens_no_case() {
    let mailbox = Mailbox::new();
    for week in 0..8 {
        mailbox.deliver(&issue(week * 168, TEXT));
    }
    let lesson = "Final reminder: your lesson is waiting";
    let place = |at, text: &str| {
        let parts = vec![plain(&format!("{lesson}\n\n{text}"))];
        mailbox.deliver(&Mail::from(EDITOR, at, lesson, parts).newsletter())
    };
    let nag = place(1344, "Five minutes are enough.");
    assert_eq!(nag.place, Place::Unclear, "{nag:#?}");
    let end = place(
        1512,
        "Your account will be closed and all pictures in it are lost.",
    );
    assert_eq!(end.place, Place::NeedsMe, "{end:#?}");
}

fn this_one() -> Target {
    Target::Newsletter("design.weekly.example".into())
}

#[test]
fn the_general_consent_makes_plain_newsletters_quiet() {
    let mailbox = Mailbox::new();
    let before = mailbox.deliver(&issue(0, TEXT));
    assert_eq!((before.place, before.gate), (Place::Ordinary, None));
    mailbox.decide(1, Act::Quiet, Target::every_newsletter());

    let placement = mailbox.deliver(&issue(2, TEXT));
    assert_quiet(&placement, "a newsletter");
    assert_eq!(placement.gate, Some(GateAnswer::QuietBulk));

    // Marks of a newsletter prove nothing about the words.
    let kept = [
        "Hello,\n\nplease confirm your address until 15 January, or your account will be closed \
         and all pictures in it are lost.",
        "Kedves Ügyfelünk!\n\nPanasz érkezett az Ön rendszerével kapcsolatban, kérjük, válaszoljon \
         holnapig, különben letiltjuk a címet.",
    ];
    for (text, at) in kept.into_iter().zip(3..) {
        let placement = mailbox.deliver(&issue(at, text));
        assert_eq!(placement.place, Place::Unclear, "{placement:#?}");
    }
    let forged = mailbox.deliver(&issue(6, TEXT).unproven());
    assert_ne!(forged.place, Place::Quiet);
    // The same words from a sender without the marks are no newsletter.
    let mut letter = issue(7, TEXT);
    letter.content.bulk = Default::default();
    assert_ne!(mailbox.deliver(&letter).place, Place::Quiet);
}

#[test]
fn a_word_about_one_newsletter_outweighs_the_general_one() {
    let mailbox = Mailbox::new();
    mailbox.decide(1, Act::Quiet, Target::every_newsletter());
    mailbox.decide(2, Act::StayVisible, this_one());
    assert_eq!(mailbox.deliver(&issue(3, TEXT)).place, Place::Ordinary);

    mailbox.decide(4, Act::Quiet, this_one());
    let placement = mailbox.deliver(&issue(5, TEXT));
    assert_quiet(&placement, "pressed Q for this one");
    assert!(matches!(
        placement.reasons[0].value,
        ReasonValue::YouDecided {
            act: Act::Quiet,
            ..
        }
    ));
}

/// Notices whatever speaks of a fire.
struct Watchful;

impl SecondOpinion for Watchful {
    fn look(&self, content: &MessageContent, _: &[String]) -> Option<Look> {
        let start = content.alternatives.first()?.text.find("fire")?;
        let source = SourceRange {
            part: TextPart::Plain,
            start,
            end: start + 4,
        };
        Some(Look {
            weight: 3.0,
            source,
        })
    }
}

/// "Newsletters are quiet" was said about none in particular, and one that would
/// come into sight without it does so.
#[test]
fn the_general_consent_hides_nothing_that_was_noticed() {
    let mailbox = Mailbox::new().with_reader(Watchful);
    let fire = TEXT.replace("the grid", "the grid that a fire destroyed in our house");
    mailbox.decide(1, Act::Quiet, Target::every_newsletter());
    assert_quiet(&mailbox.deliver(&issue(2, TEXT)), "nothing was noticed");
    let noticed = mailbox.deliver(&issue(3, &fire));
    assert_eq!(noticed.place, Place::Unclear);
    assert_refused(&noticed, Proven::IsNotRaised, "the reader objects");

    mailbox.decide(4, Act::Quiet, this_one());
    assert_quiet(&mailbox.deliver(&issue(5, &fire)), "said about this one");
}

/// The journal names each new sender that was never in sight.
#[test]
fn the_first_mail_of_a_quiet_sender_is_marked() {
    let mailbox = Mailbox::new();
    mailbox.decide(1, Act::Quiet, Target::every_newsletter());
    let is_first = |at| {
        let placement = mailbox.deliver(&issue(at, TEXT));
        assert_quiet(&placement, "a newsletter");
        let mut reasons = placement.reasons.iter();
        reasons.any(|reason| reason.value == ReasonValue::FirstMail)
    };
    assert!(is_first(2));
    assert!(!is_first(3));
}

#[test]
fn an_important_organisation_has_no_quiet_newsletter() {
    use letter_attention::{AnswerWay, Ledger, Organisation, OrganisationId};
    let mailbox = Mailbox::new();
    let organisation = Organisation {
        id: OrganisationId::new("weekly.example"),
        name: "Weekly".into(),
        domains: vec!["weekly.example".into()],
        is_important: true,
        may_wake: false,
        sends_infrastructure: false,
        panel: None,
        answer_way: AnswerWay::Unknown,
    };
    mailbox
        .book
        .save_organisation(&organisation)
        .expect("saved");
    for target in [Target::every_newsletter(), this_one()] {
        mailbox.decide(1, Act::Quiet, target);
        assert_eq!(mailbox.deliver(&issue(2, TEXT)).place, Place::Unclear);
    }
}
