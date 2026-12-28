//! Newsletters of the last months that nobody cleaned up, so that there is
//! something to do for a plan about many mails.

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{Address, FolderRole};
use rust_i18n::t;

use super::{
    Mail,
    post::Envelope,
    world::{PERSONAL, Person, STUDIO, WORK},
};

struct Series {
    /// Key of the subject and body under `demo.weekly`.
    text: &'static str,
    from: Person,
    account: &'static str,
    /// Days between two issues.
    every: i64,
}

const SERIES: [Series; 6] = [
    series("tools", ("Tool Shed", "news@tool-shed.example"), WORK, 2),
    series(
        "prints",
        ("Paper Trail", "hello@paper-trail.example"),
        STUDIO,
        3,
    ),
    series(
        "fonts",
        ("Letterform", "weekly@letterform.example"),
        STUDIO,
        7,
    ),
    series(
        "trains",
        ("Slow Trains", "offers@slow-trains.example"),
        PERSONAL,
        4,
    ),
    series(
        "books",
        ("Shelf Life", "post@shelf-life.example"),
        PERSONAL,
        3,
    ),
    series(
        "talks",
        ("Evening Talks", "digest@evening-talks.example"),
        WORK,
        7,
    ),
];
/// How far back they go.
const DAYS: i64 = 150;
/// The first one is so old that it does not stand among the news of the day.
const YOUNGEST: TimeDelta = TimeDelta::hours(31);

const fn series(text: &'static str, from: Person, account: &'static str, every: i64) -> Series {
    Series {
        text,
        from,
        account,
        every,
    }
}

pub(super) fn mails(now: DateTime<Utc>) -> impl Iterator<Item = Mail> {
    SERIES.iter().flat_map(move |series| {
        let issues = DAYS / series.every;
        (0..issues).map(move |back| {
            let at = now - YOUNGEST - TimeDelta::days(back * series.every);
            series.issue(issues - back, at, back > 30)
        })
    })
}

impl Series {
    fn issue(&self, number: i64, at: DateTime<Utc>, seen: bool) -> Mail {
        let name = format!("{}-{number}", self.text);
        let subject = t!(
            format!("demo.weekly.{}.subject", self.text),
            number = number
        );
        let body = t!(format!("demo.weekly.{}.body", self.text));
        let raw = Envelope {
            name: &name,
            from: Address::new(self.from.0, self.from.1),
            to: self.account,
            subject: &subject,
            at,
            answers: None,
            is_proven: Some(true),
            is_newsletter: true,
        }
        .plain(&body);
        Mail {
            name,
            account: self.account,
            role: FolderRole::Inbox,
            at,
            seen,
            raw,
        }
    }
}
