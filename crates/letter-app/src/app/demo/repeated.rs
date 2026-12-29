//! Mail that comes again and again: reports of machines, and newsletters that
//! the owner opens or does not.

use super::world::{DAY, HOUR, Letter, OPS, PERSONAL, Person, STUDIO, letter, read};

const HOST: Person = ("Host Nord", "support@host-nord.example");
const WATCH: Person = ("Harbour Watch", "alerts@harbour-watch.example");

/// Name, address, account, days between two issues, and how many of ten are
/// opened.
const NEWSLETTERS: [(&str, &str, &str, i64, i64); 6] = [
    ("Lamp Shop", "deals@lamp-shop.example", PERSONAL, 1, 0),
    ("Job Board Brno", "jobs@job-board.example", PERSONAL, 2, 1),
    (
        "Tickets and Concerts",
        "week@concerts.example",
        PERSONAL,
        3,
        0,
    ),
    ("Type Weekly", "hello@type-weekly.example", STUDIO, 7, 9),
    ("Rust Digest", "digest@rust-digest.example", OPS, 7, 10),
    ("Paper Fair", "news@paper-fair.example", STUDIO, 9, 3),
];
/// How far back they go.
const REACH: i64 = 80;

/// Outages of one server: how many hours ago, and for how many minutes.
const OUTAGES: [(i64, i64); 9] = [
    (31, 7),
    (52, 9),
    (75, 41),
    (100, 8),
    (149, 10),
    (221, 9),
    (390, 12),
    (610, 6),
    (900, 9),
];

pub(super) fn repeated() -> impl Iterator<Item = (String, Letter)> {
    newsletters().chain(reports()).chain(outages())
}

fn newsletters() -> impl Iterator<Item = (String, Letter)> {
    let senders = NEWSLETTERS.into_iter().enumerate();
    senders.flat_map(|(sender, (name, address, account, every, opened))| {
        (0..REACH / every).map(move |number| {
            let issue = REACH / every - number;
            let source = format!(
                "Subject: {name}, issue {issue}\n\n\
                 This is issue {issue}, with three stories and many pictures.\n\n{name}"
            );
            let letter = Letter {
                name: "newsletter",
                source: source.into(),
                account,
                person: (name, address),
                minutes_ago: number * every * DAY + DAY + 2 * HOUR,
                seen: number * 7 % 10 < opened,
                is_newsletter: true,
                ..letter!("backup", OPS, HOST, 0)
            };
            (format!("newsletter-{sender}-{number}"), letter)
        })
    })
}

/// The backup of each night before the last one.
fn reports() -> impl Iterator<Item = (String, Letter)> {
    (1..24).map(|night| {
        let report = read(letter!("backup", OPS, HOST, night * DAY + 9 * HOUR));
        (format!("backup-{night}"), report)
    })
}

fn outages() -> impl Iterator<Item = (String, Letter)> {
    OUTAGES
        .into_iter()
        .enumerate()
        .flat_map(|(number, (hours, lasted))| {
            let begin = hours * HOUR;
            [
                (
                    format!("down-{number}"),
                    read(letter!("server_down", OPS, WATCH, begin)),
                ),
                (
                    format!("up-{number}"),
                    read(letter!("server_up", OPS, WATCH, begin - lasted)),
                ),
            ]
        })
}
