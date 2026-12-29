//! The preview: which mails become one text, and what it may contain.

use letter_attention::{Act, Hindrance, Proven, QuietProposal};

use crate::{
    notices::{NO_ACTION, Notice, end},
    world::{Mail, Mailbox, assert_quiet, assert_refused, hour},
};

fn propose(mailbox: &Mailbox, mails: &[Mail]) -> QuietProposal {
    let examples: Vec<_> = mails.iter().map(|mail| mailbox.example(mail)).collect();
    mailbox.propose(&examples)
}

fn with(at: i64, more: &str) -> Mail {
    let mut mail = Notice::default().mail(at);
    mail.content.alternatives[0].text.push_str(more);
    mail
}

/// The most dangerous mistake of an approval: one mail among many asked for
/// something, and from then on the question is part of the known text.
#[test]
fn a_rare_sentence_does_not_become_known_among_many() {
    let mailbox = Mailbox::deaf();
    let question = "\n\nTell us what you did about it.";
    let mut mails: Vec<_> = (3..60)
        .map(|day| Notice::default().mail(-24 * day))
        .collect();
    mails.extend([with(-1, question), with(-2, question)]);
    // Two that lack a sentence do not make it optional either.
    for at in [-3, -4] {
        let mut mail = Notice::default().mail(at);
        let part = &mut mail.content.alternatives[0];
        part.text = part.text.replace(NO_ACTION, "");
        mails.push(mail);
    }

    mails.push(end(-5));

    let mut proposal = propose(&mailbox, &mails);

    let found: Vec<_> = proposal
        .texts
        .iter()
        .map(|text| (text.messages.len(), text.is_ticked, text.hindrance))
        .collect();
    let rare = Some(Hindrance::SeenRarely);
    assert_eq!(
        found,
        [
            (57, true, None),
            (2, false, rare),
            (2, false, rare),
            (1, false, rare)
        ]
    );

    proposal.texts.retain(|text| text.is_ticked);
    mailbox.accept(Act::Quiet, proposal, None);
    assert_quiet(
        &mailbox.deliver(&Notice::default().mail(1)),
        "the usual one",
    );
    let asks = mailbox.deliver(&with(2, question));
    assert_refused(&asks, Proven::HasOnlyKnownSentences, "the question");
}

#[test]
fn the_user_sees_and_changes_what_must_be_there() {
    let mailbox = Mailbox::new();
    let mails: Vec<_> = (1..13)
        .map(|day| {
            Notice {
                has_reference: day > 4,
                ..Notice::default()
            }
            .mail(-24 * day)
        })
        .collect();

    let mut proposal = propose(&mailbox, &mails);

    assert_eq!(proposal.read_since, Some(hour(-24 * 12)));
    let [text] = proposal.texts.as_mut_slice() else {
        panic!("one text: {proposal:#?}");
    };
    assert_eq!(text.messages.len(), 12);
    assert_eq!(text.messages[0], mails[0].key());
    let of = |start: &str| {
        let found = text.sentences.iter().find(|it| it.words.contains(start));
        found.expect("the sentence is shown").clone()
    };
    let detected = of("We have just");
    assert_eq!(
        detected.words, "We have just detected an attack on IP address # (#).",
        "what may differ is not shown as if it were asked for"
    );
    assert!(detected.is_required);
    let reference = of("Reference");
    assert_eq!((reference.is_required, reference.missing_in), (false, 4));

    text.text.require(reference.hash, true);
    mailbox.accept(Act::Quiet, proposal, None);
    let short = Notice {
        has_reference: false,
        ..Notice::default()
    };
    let placement = mailbox.deliver(&short.mail(1));
    assert_refused(&placement, Proven::HasEveryRequiredSentence, "asked for");
}

#[test]
fn mail_that_comes_forward_anyway_is_listed_apart() {
    let mailbox = Mailbox::new();
    let complaint = |at| {
        Mail::plain(
            at,
            "Copyright complaint [Ticket#388]",
            "We have received a complaint about your server. Please send us your statement within \
             24 hours, or the IP address will be locked.",
        )
    };
    let points = |at| {
        Mail::plain(
            at,
            "New message",
            "Hello Alex, you have a new message in your account. Log in to read the message.",
        )
    };
    let mut mails: Vec<_> = (1..4)
        .map(|day| Notice::default().mail(-24 * day))
        .collect();
    mails.extend([complaint(-5), complaint(-6), complaint(-7)]);
    mails.extend([points(-8), points(-9), points(-10)]);
    mails.push(Notice::default().mail(-11).unproven());
    let mut cut = Notice::default().mail(-12);
    cut.content.alternatives[0].is_complete = false;
    mails.extend([cut, end(-13)]);

    let proposal = propose(&mailbox, &mails);

    let texts: Vec<_> = proposal
        .texts
        .iter()
        .map(|text| (text.text.label.as_str(), text.hindrance))
        .collect();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts.contains(&("Attack detected on 192.0.2.1", None)));
    assert!(texts.contains(&("New message", Some(Hindrance::PointsElsewhere))));
    let count = |why| proposal.others.iter().filter(|it| it.why == why).count();
    let others = [Hindrance::Raised, Hindrance::NotProven, Hindrance::NotRead].map(count);
    assert_eq!(others, [3, 1, 1], "{:#?}", proposal.others);

    // Ticked in spite of the warning, it still speaks for nothing.
    mailbox.accept(Act::Quiet, proposal, None);
    let placement = mailbox.deliver(&points(1));
    assert_refused(&placement, Proven::SpeaksForItself, "only a pointer");
}

#[test]
fn one_subject_with_many_bodies_is_many_texts() {
    let mailbox = Mailbox::deaf();
    let body = |at, about: &str| {
        let text = format!(
            "Hello Alex,\n\n{about}\n\nHost Nord, the company with the servers in the north"
        );
        Mail::plain(at, "A message about your service", &text)
    };
    let mut mails: Vec<_> = (1..4)
        .map(|day| {
            body(
                -24 * day,
                "The network was repaired last night. All ran on.",
            )
        })
        .collect();
    mails.extend((4..7).map(|day| {
        body(
            -24 * day,
            "A new version of the panel is there. It has more colours.",
        )
    }));

    let proposal = propose(&mailbox, &mails);
    assert_eq!(proposal.texts.len(), 2, "{proposal:#?}");
    mailbox.accept(Act::Quiet, proposal, None);

    // Every sentence is known, and no single text has them all.
    let mixed = body(
        1,
        "The network was repaired last night. It has more colours.",
    );
    let placement = mailbox.deliver(&mixed);
    assert_refused(&placement, Proven::HasOnlyKnownSentences, "a mixture");
}

#[test]
fn what_is_quiet_already_is_not_offered_again() {
    let mailbox = Mailbox::new();
    let mut mails: Vec<_> = (1..4)
        .map(|day| Notice::default().mail(-24 * day))
        .collect();
    mailbox.approve(Act::Quiet, &mails);
    let news = "Hello Alex,\n\nthe colours of the panel are new.";
    mails.push(Mail::plain(-1, "New colours", news));

    let proposal = propose(&mailbox, &mails);

    let labels: Vec<_> = proposal.texts.iter().map(|it| &it.text.label).collect();
    assert_eq!(labels, ["New colours"]);
    assert!(propose(&mailbox, &mails[..0]).texts.is_empty());
}
