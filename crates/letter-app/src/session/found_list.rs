//! The list of the first look: which cases it shows, and in what order.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{CaseId, Party, ReturnItem};

use super::{
    Session,
    attention_state::{CaseRow, DueTime},
};

/// So many are shown before "Open all".
const SHOWN: usize = 12;
/// A date missed since then may still be saved.
const LATELY: TimeDelta = TimeDelta::days(14);
/// From here on a plain list is too long to go through.
const GROUPED: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundLine {
    /// Cases that wait until the pointer leaves the list.
    Withheld(usize),
    /// Who the cases below are from, and how many there are.
    Party(String, usize),
    Case(CaseId),
    /// Cases behind "Open all".
    More(usize),
}

impl Session {
    pub fn found_lines(&self) -> Vec<FoundLine> {
        let state = &self.attention;
        let cases = self.found_cases();
        let withheld = Some(state.withheld.len()).filter(|count| *count > 0);
        let mut lines: Vec<_> = withheld.map(FoundLine::Withheld).into_iter().collect();
        lines.extend(arranged(&cases, state.shows_all_found));
        lines
    }

    /// Every case of the list, in its order.
    pub fn found_cases(&self) -> Vec<&CaseRow> {
        let state = &self.attention;
        let is_shown = |case: &&CaseRow| !state.withheld.contains(&ReturnItem::Case(case.id));
        let mut cases: Vec<_> = state.board.needs_me.iter().filter(is_shown).collect();
        let now = Utc::now();
        cases.sort_by_key(|case| standing(case.due, now));
        cases
    }

    /// What J and K walk over on the first look.
    pub(super) fn items_of_first_look(&self) -> Vec<ReturnItem> {
        let cases = self
            .found_lines()
            .into_iter()
            .filter_map(|line| match line {
                FoundLine::Case(id) => Some(ReturnItem::Case(id)),
                _ => None,
            });
        cases.chain(self.attention.unclear_lines()).collect()
    }

    pub fn show_all_found(&mut self, cx: &mut gpui::Context<Self>) {
        self.attention.shows_all_found = true;
        cx.notify();
    }
}

/// Now begins with what is overdue. Here that would be a year of missed dates,
/// with the one ticket that can still be answered behind "Open all".
fn standing(due: DueTime, now: DateTime<Utc>) -> (u8, i64) {
    match due {
        DueTime::At { at, .. } => (0, at.timestamp()),
        DueTime::Passed(at) if now - at < LATELY => (1, -at.timestamp()),
        DueTime::Passed(at) => (3, -at.timestamp()),
        _ => (2, 0),
    }
}

fn arranged(cases: &[&CaseRow], shows_all: bool) -> Vec<FoundLine> {
    let line = |case: &&CaseRow| FoundLine::Case(case.id);
    // One more row says no less than "1 more".
    if !shows_all && cases.len() > SHOWN + 1 {
        let shown = cases.iter().take(SHOWN).map(line);
        return shown
            .chain([FoundLine::More(cases.len() - SHOWN)])
            .collect();
    }
    if cases.len() <= GROUPED {
        return cases.iter().map(line).collect();
    }
    // The most urgent case brings the others of its party along.
    let mut groups: Vec<(&Party, Vec<&&CaseRow>)> = Vec::new();
    for case in cases {
        match groups.iter_mut().find(|(party, _)| **party == case.party) {
            Some((_, group)) => group.push(case),
            None => groups.push((&case.party, vec![case])),
        }
    }
    let mut lines = Vec::new();
    for (_, group) in groups {
        let who = group
            .first()
            .map_or_else(String::new, |case| case.who.clone());
        lines.push(FoundLine::Party(who, group.len()));
        lines.extend(group.into_iter().map(line));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cases(count: i64) -> Vec<CaseRow> {
        let case = |id| CaseRow {
            party: Party::Person(format!("p{}@person.example", id % 2)),
            who: format!("Person {}", id % 2),
            ..CaseRow::sample(id)
        };
        (0..count).map(case).collect()
    }

    #[test]
    fn a_long_list_is_cut_and_then_grouped_by_who_wrote() {
        let many = cases(41);
        let many: Vec<_> = many.iter().collect();

        let first = arranged(&many, false);
        assert_eq!(first.len(), SHOWN + 1);
        assert_eq!(first.last(), Some(&FoundLine::More(29)));

        let all = arranged(&many, true);
        assert_eq!(all.len(), 43);
        assert_eq!(all[0], FoundLine::Party("Person 0".into(), 21));
        assert_eq!(all[22], FoundLine::Party("Person 1".into(), 20));

        let few = arranged(&many[..13], false);
        assert_eq!(few.len(), 13, "one more row needs no button");
    }

    #[test]
    fn what_can_still_be_answered_stands_before_old_misses() {
        let now = Utc::now();
        let on = |days| now + TimeDelta::days(days);
        let ahead = |days| DueTime::At {
            at: on(days),
            is_uncertain: false,
        };
        let mut dues = [
            DueTime::Passed(on(-300)),
            DueTime::Passed(on(-20)),
            DueTime::None,
            DueTime::Passed(on(-2)),
            ahead(5),
            ahead(1),
        ];
        dues.sort_by_key(|due| standing(*due, now));
        let expected = [
            ahead(1),
            ahead(5),
            DueTime::Passed(on(-2)),
            DueTime::None,
            DueTime::Passed(on(-20)),
            DueTime::Passed(on(-300)),
        ];
        assert_eq!(dues, expected);
    }
}
