//! Which lines Now consists of, from top to bottom.

use letter_accounts::AccountId;
use letter_attention::{CaseId, MessageKey, ReturnItem};
use letter_core::Place;

use super::case_row::RowForm;
use crate::session::{
    Session,
    attention::{Claim, UNCLEAR_ON_NOW},
};

/// One line, told from the others by what it shows and how high it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// This page itself could not be read again.
    Unreadable,
    /// A mailbox that is not read.
    Fault(AccountId),
    /// All of them fail for one reason.
    CommonFault(AccountId),
    /// Mail that got lost between the places.
    NoPlace(u64),
    CatchingUp(Claim),
    CasesHead,
    /// Cases that wait until the pointer leaves the list.
    Withheld(usize),
    Case(CaseId, RowForm),
    /// What may be said while there is none.
    Claim,
    UnclearHead,
    Unclear(MessageKey),
    MoreUnclear,
    People,
    Later,
    Aside(Place),
    /// How far all of this can be trusted, while the sidebar has no room for
    /// it.
    Trust,
}

pub fn lines(session: &Session) -> Vec<Line> {
    let state = &session.attention;
    let board = &state.board;
    let density = session.settings.appearance.density;
    let mut lines = faults(session);

    lines.push(Line::CasesHead);
    if !state.withheld.is_empty() {
        lines.push(Line::Withheld(state.withheld.len()));
    }
    let shown = board
        .needs_me
        .iter()
        .filter(|case| !state.withheld.contains(&ReturnItem::Case(case.id)));
    let cases = shown.enumerate();
    lines.extend(cases.map(|(index, case)| Line::Case(case.id, RowForm::open(index, density))));
    if board.needs_me.is_empty() {
        lines.push(Line::Claim);
    }
    let closed = board.closed_by_them.iter();
    lines.extend(closed.map(|case| Line::Case(case.id, RowForm::Closed)));

    if board.unclear.total > 0 {
        lines.push(Line::UnclearHead);
        let entries = board.unclear.entries.iter().take(UNCLEAR_ON_NOW);
        let first = entries.filter_map(|entry| entry.rows.first());
        lines.extend(first.map(|row| Line::Unclear(row.key.clone())));
        if more_unclear(session) > 0 {
            lines.push(Line::MoreUnclear);
        }
    }
    lines.extend([Line::People, Line::Later]);
    let aside = [Place::Quiet, Place::Spam].into_iter();
    lines.extend(
        aside
            .filter(|place| since_yesterday(session, *place) > 0)
            .map(Line::Aside),
    );
    if session.has_rail() {
        lines.push(Line::Trust);
    }
    lines
}

/// What is broken stands on top and never folds away.
fn faults(session: &Session) -> Vec<Line> {
    let health = session.health.summary();
    let mut lines = Vec::new();
    if session.attention.is_unreadable {
        lines.push(Line::Unreadable);
    }
    match (&health.common_reason, health.not_read.first()) {
        (Some(_), Some(first)) if health.not_read.len() > 1 => {
            lines.push(Line::CommonFault(first.clone()));
        }
        _ => lines.extend(health.not_read.into_iter().map(Line::Fault)),
    }
    let missing = session.attention.balance.missing();
    // Without cases the claim says both of these.
    let has_claim = session.attention.board.needs_me.is_empty();
    if missing > 0 && !has_claim {
        lines.push(Line::NoPlace(missing));
    }
    if !has_claim {
        lines.extend(session.catching_up().map(Line::CatchingUp));
    }
    lines
}

/// Mails of Unclear that no line of Now stands for.
pub fn more_unclear(session: &Session) -> u64 {
    let unclear = &session.attention.board.unclear;
    let shown = unclear.entries.iter().take(UNCLEAR_ON_NOW);
    let shown: usize = shown.map(|entry| entry.rows.len()).sum();
    unclear.total.saturating_sub(shown as u64)
}

pub fn since_yesterday(session: &Session, place: Place) -> u64 {
    let mut places = session.attention.board.day.places.iter();
    places
        .find(|count| count.place == place)
        .map_or(0, |count| count.total)
}

/// The lines that two states share at both ends: only what is between them is
/// measured again, and the rest keeps its place on the screen.
pub fn changed(old: &[Line], new: &[Line]) -> (std::ops::Range<usize>, usize) {
    let same = |pair: &(&Line, &Line)| pair.0 == pair.1;
    let start = old.iter().zip(new).take_while(same).count();
    let (old_rest, new_rest) = (&old[start..], &new[start..]);
    let end = old_rest
        .iter()
        .rev()
        .zip(new_rest.iter().rev())
        .take_while(same)
        .count();
    (start..old.len() - end, new.len() - start - end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_measured_again() {
        let case = |id| Line::Case(CaseId(id), RowForm::Line);
        let old = [Line::CasesHead, case(1), case(2), Line::People, Line::Later];
        let new = [Line::CasesHead, case(2), Line::People, Line::Later];
        assert_eq!(changed(&old, &new), (1..2, 0));
        assert_eq!(changed(&new, &old), (1..1, 1));
        assert_eq!(changed(&old, &old), (5..5, 0));
        assert_eq!(changed(&[], &new), (0..0, 4));
    }
}
