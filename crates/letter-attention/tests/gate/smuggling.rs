//! News in places where a usual text has something that may change.

use letter_attention::{Act, Place, Proven, Target};
use letter_core::Alternative;

use crate::{
    notices::Notice,
    world::{Mail, Mailbox, assert_quiet, assert_refused, plain},
};

fn deaf_to(usual: &str) -> Mailbox {
    let mailbox = Mailbox::deaf();
    let examples: Vec<_> = (1..4).map(|day| of(-24 * day, usual)).collect();
    mailbox.approve(Act::Quiet, &examples);
    mailbox
}

fn of(at: i64, text: &str) -> Mail {
    Mail::plain(at, "Nightly report", text)
}

/// Every pair is one place of a text: what stands there usually, and the news.
#[test]
fn a_word_grown_together_with_a_number_or_a_name_is_still_a_word() {
    let pairs = [
        ("passed-12", "failed-13"),
        ("web-1-ok", "web-1-down"),
        ("12passed", "13failed"),
        ("active-24h", "suspended-24h"),
        ("backup.completed", "backup.failed"),
        ("job-ok.log", "job-failed.log"),
        ("0/3", "2/3"),
        ("0GB", "312GB"),
        ("0,00Kč", "1250,00Kč"),
    ];
    for (usual, news) in pairs {
        let text = |word| format!("The result of the nightly run was {word} for this machine.");
        let mailbox = deaf_to(&text(usual));
        assert_quiet(&mailbox.deliver(&of(1, &text(usual))), usual);
        let placement = mailbox.deliver(&of(2, &text(news)));
        assert_refused(&placement, Proven::HasOnlyKnownSentences, news);
    }
}

/// Hosts, ids and lengths of time stay what may change.
#[test]
fn ordinary_ids_and_hosts_still_change_freely() {
    let text = |what: &str| format!("The nightly run for {what} has started as usual today.");
    let mailbox = deaf_to(&text("web-1"));
    for what in [
        "db-prod-22",
        "mail.hostnord.example",
        "AB12-NX-77",
        "3f9a1c77-e2b0-4d5c",
        "shop.online",
        "30min",
    ] {
        assert_quiet(&mailbox.deliver(&of(1, &text(what))), what);
    }
}

/// The sender writes the name of the user in "To".
#[test]
fn the_name_of_the_recipient_hides_no_outcome() {
    let text = |word: &str| format!("Your server web-1 is now {word} for all of your visitors.");
    let named = |at, word: &str| {
        let mut mail = of(at, &text(word));
        mail.content.to[0].name = format!("Alex {word}");
        mail
    };
    let mailbox = Mailbox::deaf();
    let examples: Vec<_> = (1..4).map(|day| named(-24 * day, "available")).collect();
    mailbox.approve(Act::Quiet, &examples);
    assert_quiet(&mailbox.deliver(&named(1, "available")), "the usual one");
    assert_refused(
        &mailbox.deliver(&named(2, "suspended")),
        Proven::HasOnlyKnownSentences,
        "the name says it",
    );
}

/// Every line is known, and the answers have changed their questions.
#[test]
fn answers_of_a_table_do_not_change_places() {
    let tables = [
        // The name of a server between the question and the answer.
        (
            "Firewall:\n\nweb-1\n\non\n\nMonitoring:\n\nweb-1\n\noff",
            "Firewall:\n\nweb-1\n\noff\n\nMonitoring:\n\nweb-1\n\non",
        ),
        // The questions stand in the first row.
        (
            "Paid\n\nWatched\n\nSaved\n\nKnown\n\nyes\n\nno\n\nyes\n\nyes",
            "Paid\n\nWatched\n\nSaved\n\nKnown\n\nyes\n\nyes\n\nno\n\nyes",
        ),
        (
            "This service stays as it is:\n\nThe domain of your shop\n\n\
             This service ends next week:\n\nThe small server for tests",
            "This service stays as it is:\n\nThe small server for tests\n\n\
             This service ends next week:\n\nThe domain of your shop",
        ),
    ];
    for (usual, swapped) in tables {
        let mailbox = deaf_to(usual);
        assert_quiet(&mailbox.deliver(&of(1, usual)), usual);
        let placement = mailbox.deliver(&of(2, swapped));
        assert_refused(&placement, Proven::HasOnlyKnownSentences, swapped);
    }
}

#[test]
fn the_words_in_the_address_of_a_picture_are_read_to_the_end() {
    let pairs = [
        (
            "https://draw.hostnord.example?text=all+is+well",
            "https://draw.hostnord.example?text=pay+today",
        ),
        (
            "https://cdn.hostnord.example/n/allsystemsareoperational.png",
            "https://cdn.hostnord.example/n/yourserverhasbeensuspended.png",
        ),
        (
            "https://cdn.hostnord.example/n/report-20270104.png",
            "https://cdn.hostnord.example/n/report-20270104-bad.png",
        ),
    ];
    for (usual, news) in pairs {
        let with = |at, address: &str| {
            let mut mail = Notice::default().both(at);
            mail.content.alternatives[1].pictures.push(address.into());
            mail
        };
        let mailbox = Mailbox::deaf();
        let examples: Vec<_> = (1..4).map(|day| with(-24 * day, usual)).collect();
        mailbox.approve(Act::Quiet, &examples);
        assert_quiet(&mailbox.deliver(&with(1, usual)), usual);
        let placement = mailbox.deliver(&with(2, news));
        assert_refused(&placement, Proven::HasOnlyKnownParts, news);
    }
}

/// Anybody can write the name of a list into the head of a mail.
#[test]
fn a_stranger_does_not_borrow_the_name_of_a_quiet_newsletter() {
    let of = |from: &str, at| {
        let text: Vec<Alternative> = vec![plain(
            "Kedves olvasó!\n\nMegjelent az új szám, benne sok kép és három új írás.",
        )];
        Mail::from(from, at, "Heti levél", text).newsletter()
    };
    let editor = "editor@weekly.example";
    let mailbox = Mailbox::new();
    mailbox.deliver(&of(editor, 0));
    let list = Target::Newsletter("design.weekly.example".into());
    mailbox.decide(1, Act::Quiet, list);

    assert_quiet(&mailbox.deliver(&of(editor, 2)), "the newsletter");
    let placement = mailbox.deliver(&of("post@other.example", 3));
    assert_refused(&placement, Proven::IsTheSender, "a new sender");
    assert_eq!(placement.place, Place::Unclear);
}
