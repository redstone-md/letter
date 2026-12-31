//! The words of a notification. With hidden content they name nobody.

use std::collections::HashMap;

use chrono::{DateTime, Local, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::Case;
use rust_i18n::t;

use super::{
    plan::{Counts, Line, NotRead, Occasion, Pace, Said, Signal},
    toast::{Card, ToastFault},
};
use crate::{
    app::triage::Unexamined,
    session::{attention::due_time, attention_state::DueTime},
    shared::{
        dates::DateLabel,
        due::span,
        phrase::colon,
        plural::{grouped, plural},
    },
};

/// Desktops show only a few lines.
const LINES: usize = 4;
/// Letters. A sender may write a subject without an end.
const TITLE: usize = 160;
const BODY: usize = 600;

pub(super) struct Words {
    pub hides_content: bool,
    /// The short names of the accounts.
    pub accounts: HashMap<AccountId, String>,
    pub now: DateTime<Utc>,
}

impl Card {
    /// Mail that is here and that nobody could examine.
    pub fn unexamined(unexamined: Unexamined) -> Self {
        let (title, body) = if unexamined.is_disk_full {
            (
                t!("alert.disk_full").into_owned(),
                t!("alert.disk_full_body"),
            )
        } else {
            let count = unexamined.count as u64;
            (
                plural("alert.unexamined", count),
                t!("alert.unexamined_body"),
            )
        };
        Self {
            tag: "unexamined".into(),
            title,
            body: body.into_owned(),
            buttons: Vec::new(),
            is_silent: false,
            until: None,
        }
    }

    /// Shows the user what an alert looks and sounds like.
    pub fn test() -> Self {
        Self {
            tag: "test".into(),
            title: t!("alert.test_title").into_owned(),
            body: t!("alert.test_body").into_owned(),
            buttons: Vec::new(),
            is_silent: false,
            until: None,
        }
    }
}

impl ToastFault {
    /// Says that alerts do not arrive, and why.
    pub fn words(&self) -> String {
        match self {
            #[cfg(windows)]
            Self::SwitchedOff => t!("alert.fault.switched_off").into_owned(),
            // The words of the desktop help nobody; they are in the log.
            Self::NoAnswer | Self::Refused(_) => t!("alert.fault.no_answer").into_owned(),
            Self::Unknown(reason) => t!("alert.fault.unknown", reason = reason).into_owned(),
        }
    }
}

impl Words {
    pub fn card(&self, signal: &Signal) -> Card {
        let (title, body) = match &signal.code {
            _ if self.hides_content => self.hidden(&signal.said),
            Some(fresh) => self.open_code(fresh, &signal.said),
            None => self.open(&signal.said),
        };
        Card {
            tag: signal.tag.clone(),
            title: clipped(&title, TITLE),
            body: clipped(&body, BODY),
            buttons: self.buttons(signal),
            is_silent: signal.pace == Pace::Digest,
            until: match signal.said {
                Said::Code { until, .. } => Some(until),
                _ => None,
            },
        }
    }

    fn open(&self, said: &Said) -> (String, String) {
        match said {
            Said::Case {
                case,
                occasion,
                since,
            } => {
                let title = with_time(&case.content.title, self.time_left(case));
                let occasion = match occasion {
                    Occasion::News => None,
                    Occasion::Reminder => Some(t!("alert.reminder").into_owned()),
                    Occasion::OwnReminder => Some(t!("alert.own_reminder").into_owned()),
                };
                let who = non_empty(&case.content.who);
                let account = self.accounts.get(&case.content.account).cloned();
                (title, joined([occasion, who, account, age(*since)]))
            }
            Said::Mail { line, since, count } => {
                let title = if line.title.is_empty() {
                    t!("alert.mail").into_owned()
                } else {
                    line.title.clone()
                };
                let copies = (*count > 1).then(|| plural("alert.copies", u64::from(*count)));
                let account = self.account_of(line);
                let parts = [who_and_why(line), account, copies, age(*since)];
                (title, joined(parts))
            }
            Said::Code { who, .. } => (t!("alert.code").into_owned(), who.clone()),
            Said::Several { lines, since } => {
                let left = lines.len().saturating_sub(LINES) as u64;
                (several(lines, *since), self.rows(lines, left))
            }
            Said::NotRead(accounts) => not_read(accounts),
            Said::Digest(counts) => (digest(counts), self.rows(&counts.named, counts.unnamed)),
        }
    }

    fn hidden(&self, said: &Said) -> (String, String) {
        let title = match said {
            Said::Case { occasion, .. } if *occasion != Occasion::News => {
                t!("alert.hidden_reminder").into_owned()
            }
            Said::Case { .. } => plural("alert.cases", 1),
            Said::Mail { .. } => t!("alert.mail").into_owned(),
            Said::Code { .. } => t!("alert.code").into_owned(),
            Said::Several { lines, .. } => several(lines, None),
            Said::NotRead(accounts) => plural("tray.not_read", accounts.len() as u64),
            Said::Digest(counts) => digest(counts),
        };
        let since = match said {
            Said::Case { since, .. } | Said::Mail { since, .. } | Said::Several { since, .. } => {
                *since
            }
            _ => None,
        };
        (title, age(since).unwrap_or_default())
    }

    /// Some lines by name, and the number of those that are `left`.
    fn rows(&self, lines: &[Line], left: u64) -> String {
        let rows = lines.iter().take(LINES).map(|line| self.row(line));
        let more = (left > 0).then(|| t!("alert.more", count = grouped(left)).into_owned());
        rows.chain(more).collect::<Vec<_>>().join("\n")
    }

    fn row(&self, line: &Line) -> String {
        let time = line.case.as_ref().and_then(|case| self.time_left(case));
        let title = with_time(&line.title, time);
        joined([non_empty(&title), who_and_why(line)])
    }

    fn account_of(&self, line: &Line) -> Option<String> {
        self.accounts.get(line.account.as_ref()?).cloned()
    }

    /// Only the date of a proven and known sender runs out in hours.
    fn time_left(&self, case: &Case) -> Option<String> {
        Some(match due_time(case, self.now) {
            DueTime::Passed(at) => t!(
                "due.passed",
                time = span((self.now - at).max(TimeDelta::zero()))
            )
            .into_owned(),
            DueTime::At { at, .. }
                if case.content.has_countdown && at - self.now <= TimeDelta::hours(24) =>
            {
                t!("alert.left", time = span(at - self.now)).into_owned()
            }
            DueTime::At { at, .. } => {
                t!("alert.until", date = DateLabel::new(at).moment()).into_owned()
            }
            DueTime::NotUnderstood => t!("due.unsure").into_owned(),
            DueTime::Today | DueTime::Said(_) => t!("alert.undated").into_owned(),
            DueTime::Awaited | DueTime::None => return None,
        })
    }
}

fn with_time(title: &str, time: Option<String>) -> String {
    match time {
        Some(time) if !title.is_empty() => colon(title, time),
        Some(time) => time,
        None => title.to_owned(),
    }
}

/// Without a case it is not certain that any of them needs the user.
fn several(lines: &[Line], since: Option<DateTime<Utc>>) -> String {
    let is_certain = lines.iter().any(|line| line.case.is_some());
    let key = if is_certain {
        "alert.several"
    } else {
        "alert.mails"
    };
    let title = plural(key, lines.len() as u64);
    match age(since) {
        Some(age) => format!("{title}, {age}"),
        None => title,
    }
}

/// When it came, for what is told late.
fn age(since: Option<DateTime<Utc>>) -> Option<String> {
    let at = DateLabel::new(since?);
    let is_today = at.date() == Local::now().date_naive();
    Some(if is_today {
        t!("alert.came_at", time = at.time()).into_owned()
    } else {
        t!("alert.came_on", day = at.day(), time = at.time()).into_owned()
    })
}

fn not_read(accounts: &[NotRead]) -> (String, String) {
    let rows = accounts.iter().take(LINES).map(|account| {
        let since = account.since.map(|at| {
            let since = DateLabel::new(at).since();
            t!("alert.not_read_since", since = since).into_owned()
        });
        joined([
            Some(account.address.clone()),
            since,
            non_empty(&account.reason),
        ])
    });
    let rows: Vec<_> = rows.collect();
    (
        plural("tray.not_read", accounts.len() as u64),
        rows.join("\n"),
    )
}

/// "1 needs you, 3 unclear."
fn digest(counts: &Counts) -> String {
    let parts = [
        ("alert.digest.needs_me", counts.needs_me),
        ("alert.digest.unclear", counts.unclear),
        ("alert.digest.later", counts.later),
        ("alert.digest.not_answered", counts.not_answered),
        ("alert.digest.vanishing", counts.vanishing),
    ];
    let said: Vec<_> = parts
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(key, count)| plural(key, count))
        .collect();
    said.join(", ")
}

fn clipped(text: &str, length: usize) -> String {
    match text.char_indices().nth(length) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// Behind a guess stands only a sentence, so the user reads it and judges.
fn who_and_why(line: &Line) -> Option<String> {
    match &line.sentence {
        Some(words) => Some(t!("alert.guess", who = line.who, words = words).into_owned()),
        None => non_empty(&line.who),
    }
}

fn non_empty(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

fn joined<const N: usize>(parts: [Option<String>; N]) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}
