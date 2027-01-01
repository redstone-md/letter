//! Which lines the sheet of the first look consists of.

use letter_attention::{MessageKey, ReturnItem};
use rust_i18n::t;

use super::reading::Reading;
use crate::{
    session::{FoundLine, Session},
    shared::{
        dates::DateLabel,
        plural::{grouped, plural},
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// Something about the reading that a stamp has no room for.
    Note(String),
    /// So many mailboxes wait for their sign-in.
    SignIn(u64),
    Found(FoundLine),
    UnclearHead,
    Unclear(MessageKey),
    /// What the user put away already.
    Later,
    /// What happens and what one could do while mail is read.
    Reading(Reading),
    /// What the keys do.
    Hints,
    /// The room of a line that has nothing to say any more.
    Blank(u16),
}

impl Line {
    /// What the cursor is on when it is here.
    pub fn item(&self) -> Option<ReturnItem> {
        match self {
            Self::Found(FoundLine::Case(id)) => Some(ReturnItem::Case(*id)),
            Self::Unclear(key) => Some(ReturnItem::Mail(key.clone())),
            _ => None,
        }
    }
}

pub fn height(line: &Line) -> f32 {
    match line {
        Line::Found(FoundLine::Case(_)) => 30.,
        Line::Unclear(_) => 36.,
        Line::UnclearHead | Line::SignIn(_) => 40.,
        Line::Later => 52.,
        Line::Reading(reading) => reading.height(),
        Line::Note(_) | Line::Found(_) | Line::Hints => 32.,
        Line::Blank(height) => f32::from(*height),
    }
}

pub fn lines(session: &Session, is_wide: bool) -> Vec<Line> {
    let unclear = &session.attention.laid.unclear;
    let waiting = session.awaiting_sign_in().count() as u64;
    let sign_in = (waiting > 0).then_some(Line::SignIn(waiting));
    let mut lines: Vec<_> = sign_in.into_iter().collect();
    lines.extend(pauses(session).map(Line::Note));
    let found = session.found_lines();
    let has_finds = !found.is_empty() || unclear.pressing() > 0;
    let reading = Reading::of(session, is_wide, has_finds);
    if found.is_empty() && (has_finds || reading.is_none()) {
        lines.extend(nothing(session, waiting > 0).map(Line::Note));
    }
    lines.extend(found.into_iter().map(Line::Found));
    if unclear.total > 0 {
        lines.push(Line::UnclearHead);
        let entries = unclear.on_now();
        let first = entries.filter_map(|entry| entry.rows.first());
        lines.extend(first.map(|row| Line::Unclear(row.key.clone())));
    }
    if !session.attention.laid.later.is_empty() {
        lines.push(Line::Later);
    }
    lines.extend(reading.map(Line::Reading));
    if lines.iter().any(|line| line.item().is_some()) {
        lines.push(Line::Hints);
    }
    lines
}

/// Keeps every line in its place while the finds are the same: a line whose
/// words are over leaves its room, and a new one waits for the next visit.
pub fn settled(old: &[Line], new: Vec<Line>) -> Vec<Line> {
    let finds = |lines: &[Line]| {
        let finds = lines.iter().filter(|line| {
            matches!(
                line,
                Line::Found(_) | Line::UnclearHead | Line::Unclear(_) | Line::Later
            )
        });
        finds.cloned().collect::<Vec<_>>()
    };
    let is_wide = |lines: &[Line]| {
        lines.iter().find_map(|line| match line {
            Line::Reading(reading) => Some(reading.is_wide()),
            _ => None,
        })
    };
    let (before, after) = (is_wide(old), is_wide(&new));
    let is_resized = before.is_some() && after.is_some() && before != after;
    let has_finds = old.iter().any(|line| line.item().is_some());
    if !has_finds || is_resized || finds(old) != finds(&new) {
        return new;
    }
    let mut new: Vec<_> = new.into_iter().map(Some).collect();
    let mut take = |line: &Line| {
        let is_it = |other: &Line| {
            std::mem::discriminant(other) == std::mem::discriminant(line)
                && height(other) == height(line)
        };
        let found = new.iter_mut().find(|it| it.as_ref().is_some_and(is_it));
        found.and_then(Option::take)
    };
    let lines = old.iter().map(|line| match line {
        Line::Note(_) | Line::SignIn(_) | Line::Reading(_) => {
            take(line).unwrap_or(Line::Blank(height(line) as u16))
        }
        line => line.clone(),
    });
    lines.collect()
}

fn pauses(session: &Session) -> impl Iterator<Item = String> {
    session.accounts.iter().filter_map(|account| {
        let until = session.health.mailbox(&account.id)?.paused_until?;
        let time = DateLabel::new(until).return_words();
        let text = t!("first_look.paused", account = account.address, time = time);
        Some(text.into_owned())
    })
}

/// It never says that all is done, only what was looked at. Nothing where the
/// line about the sign-in says why there is no mail.
fn nothing(session: &Session, is_explained: bool) -> Option<String> {
    let is_reading = session.is_reading_old_mail();
    if !session.attention.is_read || is_reading && session.unread_mail() == 0 {
        return Some(t!("first_look.looking").into_owned());
    }
    let here: u64 = session.attention.board.unread.total.values().sum();
    let total = session.unread_mail();
    let board = &session.attention.board;
    let doubtful = board.unclear.pressing();
    let words = if doubtful > 0 {
        // They stand right below: "nothing found" would be wrong.
        match board.unclear.unconfirmed() {
            0 => plural("first_look.urgent", doubtful),
            all if all == doubtful => plural("first_look.doubtful", doubtful),
            some => plural("first_look.doubtful_some", some),
        }
    } else if board.waiting > 0 {
        let (read, total) = (grouped(here), grouped(total));
        let waiting = grouped(board.waiting);
        t!(
            "first_look.judging",
            read = read,
            total = total,
            waiting = waiting
        )
        .into_owned()
    } else if here == 0 && !session.health.is_everything_read() {
        if is_explained {
            return None;
        }
        t!("first_look.nothing_read").into_owned()
    } else if is_reading || here < total {
        let (read, total) = (grouped(here), grouped(total));
        t!("first_look.nothing_yet", read = read, total = total).into_owned()
    } else {
        plural("first_look.nothing", total)
    };
    Some(words)
}
