//! Which lines Now consists of, from top to bottom.

use gpui::{ListOffset, ListState};
use letter_accounts::AccountId;
use letter_attention::{CaseId, MessageKey};
use letter_core::Place;
use letter_mail::FailureKind;

use super::case_row::RowForm;
use crate::{
    session::{NowCase, Session, attention::Claim},
    shared::ui::SmoothScroll,
};

/// One line, told from the others by what it shows and how high it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// This page itself could not be read again.
    Unreadable,
    /// A mailbox that is not read.
    Fault(AccountId),
    /// Several that fail for one reason.
    CommonFault(FailureKind, Vec<AccountId>),
    /// A mailbox that soon takes no new mail.
    Full(AccountId),
    /// The folder of the user got no copy for days.
    NoCopy,
    /// Mail that got lost between the places.
    NoPlace(u64),
    CatchingUp(Claim),
    CasesHead,
    /// Cases that wait until the pointer leaves the list.
    Withheld(usize),
    Case(CaseId, RowForm),
    /// So many more alerts of the kind of this one.
    Alike(CaseId, usize),
    /// Old remains, and whether they follow.
    OldCases(usize, bool),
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
    /// Room below the last line.
    Edge,
}

pub fn lines(session: &Session) -> Vec<Line> {
    let state = &session.attention;
    let board = &state.board;
    let density = session.settings.appearance.density;
    let mut lines = vec![Line::CasesHead];
    if !state.withheld.is_empty() {
        lines.push(Line::Withheld(state.withheld.len()));
    }
    let cases = state.now_cases().into_iter().enumerate();
    lines.extend(cases.map(|(index, line)| match line {
        NowCase::Row(id) => Line::Case(id, RowForm::open(index, density)),
        NowCase::Alike(id, count) => Line::Alike(id, count),
        NowCase::Old(count) => Line::OldCases(count, state.shows_old_cases),
    }));
    if board.needs_me.is_empty() {
        lines.push(Line::Claim);
    }
    if !state.is_read {
        // Nothing is known of the rest, so nothing is said of it.
        lines.push(Line::Edge);
        return lines;
    }
    let closed = board.closed_by_them.iter();
    lines.extend(closed.map(|case| Line::Case(case.id, RowForm::Closed)));

    if board.unclear.total > 0 {
        lines.push(Line::UnclearHead);
        let entries = board.unclear.on_now();
        let first = entries.filter_map(|entry| entry.rows.first());
        lines.extend(first.map(|row| Line::Unclear(row.key.clone())));
        if more_unclear(session) > 0 || board.unclear.loading > 0 {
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
    lines.push(Line::Edge);
    lines
}

/// What is broken stands in the head, where it cannot be scrolled away.
pub fn faults(session: &Session) -> Vec<Line> {
    let health = session.health.summary();
    let mut lines = Vec::new();
    if session.attention.is_unreadable {
        lines.push(Line::Unreadable);
    }
    for (reason, accounts) in health.faults {
        lines.push(match accounts.as_slice() {
            [alone] => Line::Fault(alone.clone()),
            _ => Line::CommonFault(reason, accounts),
        });
    }
    lines.extend(session.nearly_full().cloned().map(Line::Full));
    lines.extend(session.overdue_copy().map(|_| Line::NoCopy));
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
    let shown = unclear.on_now();
    let shown: usize = shown.map(|entry| entry.rows.len()).sum();
    unclear.ready().saturating_sub(shown as u64)
}

/// How many of them name a loss or a date.
pub fn more_pressing(session: &Session) -> u64 {
    let unclear = &session.attention.board.unclear;
    let shown = unclear.on_now().flat_map(|entry| &entry.rows);
    let shown = shown.filter(|row| row.is_pressing()).count();
    unclear.pressing().saturating_sub(shown as u64)
}

pub fn since_yesterday(session: &Session, place: Place) -> u64 {
    session.attention.board.day.count(place)
}

/// The last visit to a page. Each one shows the beginning of its list; coming
/// back from a mail keeps the place.
#[derive(Default)]
pub struct Visit(u64);

impl Visit {
    pub fn begins(&mut self, session: &Session, list: &ListState, smooth: &SmoothScroll) -> bool {
        let is_new = self.0 != session.visits;
        if is_new {
            self.0 = session.visits;
            smooth.stop();
            list.scroll_to(ListOffset::default());
        }
        is_new
    }
}

/// Puts new lines into a list. One that stands at its beginning stays there:
/// what comes in above would push the reader down otherwise.
pub fn renew<L: PartialEq>(list: &ListState, old: &mut Vec<L>, new: Vec<L>) {
    let (range, count) = changed(old, &new);
    if !range.is_empty() || count > 0 {
        let top = list.logical_scroll_top();
        list.splice(range, count);
        if top.item_ix == 0 {
            list.scroll_to(top);
        }
    }
    *old = new;
}

/// The lines that two states share at both ends: only what is between them is
/// measured again, and the rest keeps its place on the screen.
fn changed<L: PartialEq>(old: &[L], new: &[L]) -> (std::ops::Range<usize>, usize) {
    let same = |pair: &(&L, &L)| pair.0 == pair.1;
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
    use letter_mail::{MailboxSpace, Usage};

    use super::*;

    #[gpui::test]
    fn a_mailbox_is_named_once_it_is_nearly_full(cx: &mut gpui::TestAppContext) {
        let (session, cx) = crate::workspace::tests::open(cx);
        session.update(cx, |session, _| {
            let ids: Vec<_> = session.accounts.iter().map(|it| it.id.clone()).collect();
            for (id, used) in ids.iter().zip([96, 97]) {
                let space = MailboxSpace {
                    measured_at: chrono::Utc::now(),
                    bytes: Some(Usage { used, limit: 100 }),
                    messages: None,
                };
                session.upkeep.seen.spaces.insert(id.clone(), space);
            }
            let faults = faults(session);
            let full = faults.iter().filter(|line| matches!(line, Line::Full(_)));
            assert_eq!(full.collect::<Vec<_>>(), [&Line::Full(ids[1].clone())]);
        });
    }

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
