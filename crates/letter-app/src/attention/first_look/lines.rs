//! Which lines the sheet of the first look consists of.

use letter_attention::{MessageKey, ReturnItem};
use letter_mail::AccountState;
use rust_i18n::t;

use super::rest;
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
    Found(FoundLine),
    UnclearHead,
    Unclear(MessageKey),
    /// What the user put away already.
    Later,
    /// What the keys do.
    Hints,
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
        Line::UnclearHead => 40.,
        Line::Later => 52.,
        Line::Note(_) | Line::Found(_) | Line::Hints => 32.,
    }
}

pub fn lines(session: &Session) -> Vec<Line> {
    let unclear = &session.attention.board.unclear;
    let mut lines: Vec<_> = pauses(session).map(Line::Note).collect();
    let found = session.found_lines();
    if found.is_empty() {
        lines.push(Line::Note(nothing(session)));
    }
    lines.extend(found.into_iter().map(Line::Found));
    if unclear.total > 0 {
        lines.push(Line::UnclearHead);
        let entries = unclear.on_now();
        let first = entries.filter_map(|entry| entry.rows.first());
        lines.extend(first.map(|row| Line::Unclear(row.key.clone())));
    }
    if !session.attention.board.later.is_empty() {
        lines.push(Line::Later);
    }
    if lines.iter().any(|line| line.item().is_some()) {
        lines.push(Line::Hints);
    }
    lines
}

fn pauses(session: &Session) -> impl Iterator<Item = String> {
    session.accounts.iter().filter_map(|account| {
        let until = session.health.mailbox(&account.id)?.paused_until?;
        let time = DateLabel::new(until).return_words();
        let text = t!("first_look.paused", account = account.address, time = time);
        Some(text.into_owned())
    })
}

/// Whether old mail is still on its way, so that no number is the last one.
pub fn is_reading(session: &Session) -> bool {
    !session.health.syncing.is_empty()
        || session.accounts.iter().any(|account| {
            let mailbox = session.health.mailbox(&account.id);
            mailbox.is_some_and(|it| matches!(it.state, AccountState::CatchingUp { .. }))
        })
}

/// It never says that all is done, only what was looked at.
fn nothing(session: &Session) -> String {
    let is_reading = is_reading(session);
    if !session.attention.is_read || is_reading && rest::unread(session) == 0 {
        return t!("first_look.looking").into_owned();
    }
    let here: u64 = session.attention.board.unread.total.values().sum();
    let total = rest::unread(session);
    let board = &session.attention.board;
    let doubtful = board.unclear.pressing();
    if doubtful > 0 {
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
        t!("first_look.nothing_read").into_owned()
    } else if is_reading || here < total {
        let (read, total) = (grouped(here), grouped(total));
        t!("first_look.nothing_yet", read = read, total = total).into_owned()
    } else {
        plural("first_look.nothing", total)
    }
}
