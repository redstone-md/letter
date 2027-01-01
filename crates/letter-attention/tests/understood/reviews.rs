//! A program that reviews code writes about the code, not about the reader.

use letter_attention::{Place, Placement, ReasonValue};
use letter_core::{Address, Alternative, AlternativeKind};

use crate::{
    TODAY, assert_in_sight, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const FORGE: &str = "notifications@forge.example";
const HEAD: &str = "@reviewer[bot] commented on this pull request.\n\n";

fn notice(name: &str, reason: &str, text: &str) -> Letter {
    let subject = "Re: [mira/shop] Fix the cart (PR #12)";
    let mut letter = Letter::new(FORGE, hour(TODAY), subject, text);
    letter.content.from[0].name = name.into();
    letter.content.cc = vec![Address::new(
        reason,
        format!("{reason}@noreply.forge.example"),
    )];
    letter
}

/// Its reports of failed runs made the forge a sender that matters.
fn deliver(letter: &Letter) -> Placement {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FORGE);
    let failure = Letter::new(FORGE, hour(TODAY - 1), "Run failed: Nightly", "Run failed.");
    mailbox.deliver(&failure);
    let placement = mailbox.deliver(letter);
    let cases = mailbox.open_cases();
    let is_case = cases
        .iter()
        .any(|case| case.messages.len() == 1 && case.last_news_at == letter.at);
    assert_eq!(placement.place == Place::NeedsMe, is_case);
    placement
}

#[test]
fn a_review_by_a_program_has_no_loss_and_no_date() {
    for words in [
        "The endpoint will block the account and disconnect the server.",
        "Please fix this before 20 February 2027, otherwise the user's account will be locked.",
        "```js\n// the certificate expires on 20 February 2027\n```",
        "Call `the server will be disconnected in 24 hours` here.",
        "<code>socket.disconnect()</code> will disconnect the server B&apos;s account in 24 hours.",
    ] {
        let placement = deliver(&notice(
            "reviewer[bot]",
            "author",
            &format!("{HEAD}{words}"),
        ));
        assert_ne!(placement.place, Place::NeedsMe, "{words}");
        for reason in placement.reasons {
            if let ReasonValue::Quote(quote) = reason.value {
                assert!(!quote.contains(['<', '&']), "{quote}");
            }
        }
    }
}

/// The page no longer shows which text is code; the plain text does.
#[test]
fn code_in_the_talk_of_people_has_no_date_in_either_text() {
    let code = "// the certificate expires on 20 February 2027";
    let mut letter = notice(
        "Mira",
        "author",
        &format!("Look at this:\n\n```\n{code}\n```"),
    );
    letter.content.alternatives.push(Alternative::whole(
        AlternativeKind::Html,
        format!("Look at this:\n{code}"),
    ));
    assert_ne!(deliver(&letter).place, Place::NeedsMe);
}

/// Words between three backticks on one line are no block, and people paste the
/// notice of a registrar into one.
#[test]
fn what_a_person_says_beside_code_or_quotes_in_it_counts() {
    for text in [
        "```npm test``` is red.\n\nYour account will be suspended on 20 February 2027.",
        "```\nerror 7\n\nYour certificate expires tomorrow, please renew it.",
        "The registrar writes:\n\n```\nbirch.example expires on 20 February 2027.\n```",
    ] {
        let placement = deliver(&notice("Mira", "mention", text));
        assert_eq!(placement.place, Place::NeedsMe, "{text}");
    }
    let pasted = "```\nDear operator, your account will be suspended.\n```\nFYI";
    assert_in_sight(&deliver(&notice("Mira", "mention", pasted)), pasted);
}

#[test]
fn what_waits_for_the_user_stays_in_sight() {
    let failed = "Deployment failed. The build of project shop exited with code 1.";
    for (name, reason, text) in [
        ("deployer[bot]", "author", failed.to_owned()),
        ("deployer[bot]", "author", format!("```\n{failed}\n```")),
        (
            "renewer[bot]",
            "review_requested",
            "@renewer[bot] requested your review on: #13".into(),
        ),
        (
            "Mira",
            "review_requested",
            "@mira requested your review on: #12".into(),
        ),
        (
            "Mira",
            "mention",
            "@alex the server will be suspended tomorrow, please pay.".into(),
        ),
    ] {
        assert_in_sight(&deliver(&notice(name, reason, &text)), &text);
    }
}

/// The same words of anybody else are about the reader.
#[test]
fn a_warning_of_the_forge_itself_is_a_case() {
    let text = "Your account will be locked on 20 February 2027.";
    let mut letter = notice("Forge", "author", text);
    letter.content.cc.clear();
    assert_eq!(deliver(&letter).place, Place::NeedsMe);
    let letter = notice("Forge", "security_alert", text);
    assert_eq!(deliver(&letter).place, Place::NeedsMe);
}

#[test]
fn a_date_is_quoted_without_markup() {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, FORGE);
    let text = "B&apos;s <b>server</b> will be suspended on 20 February 2027.";
    let letter = Letter::new(FORGE, hour(TODAY), "Your server", text);
    mailbox.deliver(&letter);
    let case = mailbox.case_of(&letter);
    let words = "B's server will be suspended on 20 February 2027.";
    assert_eq!(case.content.due.expect("a date").quote.text, words);
    let loss = case.content.consequence.expect("a loss").text;
    assert!(words.contains(&loss), "{loss}");
}

/// A program may also speak of what the reader himself has. What it tells him
/// about the changed program stays talk.
#[test]
fn a_warning_about_something_of_the_reader_is_a_case() {
    for words in [
        "Your access token expires on 20 February 2027.",
        "All checks passed. Your certificate for birch.example will expire on 20 February 2027.",
        "Your domain birch.example expires on 20 February 2027. Renew it in the panel.",
        "Your subscription ends on 20 February 2027 because the payment failed.",
    ] {
        let mail = notice("reviewer[bot]", "author", &format!("{HEAD}{words}"));
        assert_eq!(deliver(&mail).place, Place::NeedsMe, "{words}");
    }
    for words in [
        "Your access token expires in 15 minutes, so refresh it.",
        "Your pull request will be closed on 20 February 2027.",
        "The certificate in this test expires on 20 February 2027.",
        "The text “Your token expires on 20 February 2027” is not translated.",
        "Use `Your token expires on 20 February 2027` as the title.",
        "```\nYour access token expires on 20 February 2027.\n```",
    ] {
        let mail = notice("reviewer[bot]", "author", &format!("{HEAD}{words}"));
        assert_ne!(deliver(&mail).place, Place::NeedsMe, "{words}");
    }
}
