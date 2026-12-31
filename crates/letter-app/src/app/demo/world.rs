//! Who writes to the owner of the demo, and when. The mail lies beside this
//! file in five languages. Everything in it is invented.

use std::borrow::Cow;

use letter_mail::FolderRole;

pub(super) const OWNER: &str = "Mira Sol";
pub(super) const WORK: &str = "mira@northwind.example";
pub(super) const PERSONAL: &str = "mira.sol@letterbox.example";
pub(super) const OPS: &str = "ops@northwind.example";
pub(super) const STUDIO: &str = "mira@atelier-sol.example";
pub(super) const FIRM: &str = "mira.sol@schranka.example";
pub(super) const POSHTA: &str = "mira.sol@poshta.example";
pub(super) const SAILING: &str = "club@harbour-sailing.example";
/// Its password was changed on the server, so nobody can read it.
pub(super) const UNIVERSITY: &str = "m.sol@univerzita.example";

pub(super) const ADDRESSES: [&str; 12] = [
    WORK,
    PERSONAL,
    OPS,
    STUDIO,
    FIRM,
    POSHTA,
    SAILING,
    UNIVERSITY,
    "billing@northwind.example",
    "shop@atelier-sol.example",
    "mira.sol@pochta.example",
    "archive@letterbox.example",
];

/// A visible name and an address.
pub(super) type Person = (&'static str, &'static str);

const SCHOOL: Person = ("Hill School", "office@hill-school.example");
const HOST: Person = ("Host Nord", "support@host-nord.example");
/// Marked as important, with their domains.
pub(super) const IMPORTANT: [(&str, &str); 4] = [
    ("Hill School", "hill-school.example"),
    ("Host Nord", "host-nord.example"),
    ("Маяк Домены", "mayak-registrar.example"),
    ("Причал Хостинг", "prychal.example"),
];

const REGISTRAR: Person = ("Маяк Домены", "domains@mayak-registrar.example");
const PIER: Person = ("Причал Хостинг", "billing@prychal.example");
const MARKETA: Person = ("Markéta Dvořáková", "m.dvorakova@galerie-most.example");
const OLENA: Person = ("Олена Бондар", "olena@hotel-lyman.example");
const PAVEL: Person = ("Павел Громов", "pavel@sailing-school.example");
const FORGER: Person = ("PayService", "service@pay-service-help.example");
const PAYMENTS: Person = ("Harbour Pay", "news@harbour-pay.example");
const WORKSHOP: Person = ("Jonas Wieland", "wieland@werkstatt-hafen.example");
const GALLERY: Person = ("Galerie am Kanal", "post@galerie-kanal.example");
const STRANGER: Person = ("Kateřina Součková", "katerina@souckova.example");

pub(super) const HOUR: i64 = 60;
pub(super) const DAY: i64 = 24 * HOUR;

/// One mail from a file.
pub(super) struct Letter {
    pub name: &'static str,
    pub source: Cow<'static, str>,
    pub account: &'static str,
    /// The other side: who wrote it, or whom the owner wrote to.
    pub person: Person,
    pub role: FolderRole,
    pub minutes_ago: i64,
    pub seen: bool,
    /// The server could confirm the sender.
    pub is_proven: bool,
    pub answers: Option<&'static str>,
    pub is_newsletter: bool,
    /// The words on the button of a designed mail, and the site it leads to.
    pub button: Option<(&'static str, &'static str)>,
}

macro_rules! letter {
    ($name:literal, $account:expr, $person:expr, $minutes:expr) => {
        $crate::app::demo::world::Letter {
            name: $name,
            source: std::borrow::Cow::Borrowed(include_str!(concat!("mails/", $name, ".eml"))),
            account: $account,
            person: $person,
            role: letter_mail::FolderRole::Inbox,
            minutes_ago: $minutes,
            seen: false,
            is_proven: true,
            answers: None,
            is_newsletter: false,
            button: None,
        }
    };
}
pub(super) use letter;

/// Everything except the notices of the provider.
pub(super) fn letters() -> Vec<Letter> {
    vec![
        letter!("school", PERSONAL, SCHOOL, 2 * HOUR - 5),
        letter!("ticket", OPS, HOST, 3 * HOUR - 10),
        read(letter!("disk_earlier", OPS, HOST, 140 * DAY)),
        read(letter!("disk", OPS, HOST, 30 * HOUR)),
        Letter {
            answers: Some("disk"),
            ..letter!("disk_closed", OPS, HOST, 25)
        },
        letter!("backup", OPS, HOST, 9 * HOUR),
        letter!("domain", STUDIO, REGISTRAR, 20 * HOUR),
        letter!("invoice", POSHTA, PIER, 2 * DAY + HOUR),
        sent(letter!("offer_sent", FIRM, MARKETA, 6 * DAY)),
        letter!("offer", FIRM, MARKETA, 5 * HOUR),
        sent(letter!("olena_sent", POSHTA, OLENA, 8 * DAY)),
        read(letter!("olena", POSHTA, OLENA, 25 * HOUR)),
        sent(letter!("pavel_sent", SAILING, PAVEL, 7 * DAY)),
        Letter {
            is_proven: false,
            ..letter!("closing", WORK, FORGER, 11 * HOUR)
        },
        letter!("terms", STUDIO, PAYMENTS, 14 * HOUR),
        letter!("brno", STUDIO, STRANGER, 16 * HOUR),
        read(letter!("kiln", STUDIO, WORKSHOP, 28 * HOUR)),
        Letter {
            is_newsletter: true,
            button: Some(("Zum Programm", "https://galerie-kanal.example")),
            ..read(letter!("spring", STUDIO, GALLERY, 31 * HOUR))
        },
    ]
}

fn sent(letter: Letter) -> Letter {
    Letter {
        role: FolderRole::Sent,
        ..read(letter)
    }
}

pub(super) fn read(letter: Letter) -> Letter {
    Letter {
        seen: true,
        ..letter
    }
}

/// Thirty attacks in fifteen days, two notices each. The ticket stands among
/// them, from the same sender.
pub(super) fn notices() -> impl Iterator<Item = (String, Letter)> {
    (0..30_i64).flat_map(|number| {
        let begin = number * 12 * HOUR + 4 * HOUR;
        let end = begin - 9;
        let seen = number > 2;
        [
            (
                format!("attack-{number}"),
                Letter {
                    seen,
                    ..letter!("attack", OPS, HOST, begin)
                },
            ),
            (
                format!("attack-over-{number}"),
                Letter {
                    seen,
                    ..letter!("attack_over", OPS, HOST, end)
                },
            ),
        ]
    })
}
