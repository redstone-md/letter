//! News in places where a usual text has something that may change.

use letter_attention::{Act, Place, Proven, Target};
use letter_core::Alternative;

use crate::{
    notices::Notice,
    world::{HOST, Mail, Mailbox, assert_quiet, assert_refused, plain},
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
        ("server.started", "domain.transferred"),
        ("server.started", "server.wiped"),
        ("shop-1", "hacked-1"),
        ("shop-1", "shop-1-stolen"),
        ("shop-1", "shop-1-closed"),
        ("диск1-цел", "диск1-разрушен"),
        ("диск1-цел", "диск1-пуст"),
        ("25", "-25"),
        ("25", "\u{2212}25"),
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

#[test]
fn sizes_and_lengths_of_time_change_with_their_units() {
    let pairs = [
        ("980 MB", "1.1 GB"),
        ("980 МБ", "1,1 ГБ"),
        ("900 KB/s", "12 MB/s"),
        ("55 min", "1 h 5 min"),
        ("55 minutes", "1 hour and 5 minutes"),
        ("55 минут", "1 час 5 минут"),
    ];
    for (usual, other) in pairs {
        let text = |what: &str| format!("The nightly run took {what} of the whole machine.");
        let mailbox = deaf_to(&text(usual));
        assert_quiet(&mailbox.deliver(&of(1, &text(other))), other);
    }
    let text = |what: &str| format!("The machine was down for {what} in the whole month.");
    let mailbox = deaf_to(&text("0 h 0 min"));
    let placement = mailbox.deliver(&of(1, &text("5 h 3 min")));
    assert_refused(&placement, Proven::HasOnlyKnownSentences, "a long time");
}

/// One failure a night is usual, sixty are not.
#[test]
fn a_known_line_that_comes_far_more_often_is_news() {
    let report = |lines: usize| {
        let lines = (1..=lines).map(|it| format!("The backup of web-{it} did not run tonight."));
        lines.collect::<Vec<_>>().join("\n\n")
    };
    let mailbox = Mailbox::deaf();
    let examples = [(1, 2), (2, 1), (3, 4)].map(|(day, lines)| of(-24 * day, &report(lines)));
    mailbox.approve(Act::Quiet, &examples);
    for lines in [1, 5, 8] {
        assert_quiet(&mailbox.deliver(&of(1, &report(lines))), "a usual night");
    }
    let placement = mailbox.deliver(&of(2, &report(60)));
    assert_refused(&placement, Proven::HasOnlyKnownSentences, "sixty");
}

/// The list shows it before anything of the mail.
#[test]
fn the_name_of_the_sender_says_nothing_new() {
    let named = |at, name: &str, address: &str| {
        let text = "The nightly run has started as usual on every machine today.";
        let mut mail = Mail::from(address, at, "Nightly report", vec![plain(text)]);
        mail.content.from[0].name = name.into();
        mail
    };
    let mailbox = Mailbox::deaf();
    let examples = [1, 2, 3].map(|day| named(-24 * day, "Host Nord 24", HOST));
    mailbox.approve(Act::Quiet, &examples);
    let other_desk = "backup@hostnord.example";
    let usual = mailbox.deliver(&named(1, "Host Nord 25", other_desk));
    assert_quiet(&usual, "another desk");
    for name in ["Host Nord: your server is locked", ""] {
        let placement = mailbox.deliver(&named(2, name, HOST));
        assert_refused(&placement, Proven::HasKnownName, name);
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

/// Every way to write nothing says the same, and never what a number says.
#[test]
fn a_zero_stays_apart_in_every_script_and_length() {
    let text = |count: &str| format!("The nightly copy is done. Errors: {count} files.");
    let mailbox = deaf_to(&text("7"));
    for number in ["12", "٣", "5 000"] {
        assert_quiet(&mailbox.deliver(&of(1, &text(number))), number);
    }
    for zero in ["0", "000", "0x0", "０", "०", "٠", "0.00"] {
        let placement = mailbox.deliver(&of(1, &text(zero)));
        assert_refused(&placement, Proven::HasOnlyKnownSentences, zero);
    }
}
