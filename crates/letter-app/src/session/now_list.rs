//! The cases of Now: which rows it shows, and what it folds.

use letter_attention::{CaseId, Party, ReturnItem};

use super::{
    Session,
    attention_state::{AttentionState, CaseRow, DueTime},
};

/// From so many on, alerts of one kind are folded.
const MANY: usize = 4;
/// Of those, so many are shown: the newest.
const SHOWN: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NowCase {
    Row(CaseId),
    /// So many more like the row above, this one among them.
    Alike(CaseId, usize),
    /// So many old remains. They follow when they were opened.
    Old(usize),
}

/// What alerts of one kind have in common: who writes, and how the subject
/// begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    party: Party,
    words: Vec<String>,
}

impl Kind {
    /// `None` for a case that must stand by itself: one with a date, with a
    /// number, from a person, or put there by the user.
    fn of(case: &CaseRow) -> Option<Self> {
        let is_alert = matches!(case.due, DueTime::Today | DueTime::Said(_))
            && matches!(case.party, Party::Organisation(_))
            && case.case_number.is_none()
            && !case.is_chosen();
        is_alert.then(|| Self {
            party: case.party.clone(),
            words: first_words(&case.title),
        })
    }
}

/// The first two words. Numbers are no words: they tell alerts of one kind
/// apart.
pub(super) fn first_words(subject: &str) -> Vec<String> {
    let words = subject.split(|sign: char| !sign.is_alphanumeric());
    let words = words.filter(|word| word.chars().any(char::is_alphabetic));
    words.take(2).map(str::to_lowercase).collect()
}

impl AttentionState {
    pub fn now_cases(&self) -> Vec<NowCase> {
        let is_shown = |case: &&CaseRow| !self.withheld.contains(&ReturnItem::Case(case.id));
        let cases = self.board.needs_me.iter().filter(is_shown);
        let (old, fresh): (Vec<_>, Vec<_>) = cases.partition(|case| case.is_old);
        let mut lines = folded(&fresh, &self.unfolded);
        if !old.is_empty() {
            lines.push(NowCase::Old(old.len()));
        }
        if self.shows_old_cases {
            lines.extend(old.iter().map(|case| NowCase::Row(case.id)));
        }
        lines
    }

    /// Cases that are no old remains.
    pub fn fresh_cases(&self) -> impl Iterator<Item = &CaseRow> {
        self.board.needs_me.iter().filter(|case| !case.is_old)
    }
}

impl Session {
    pub fn unfold_alike(&mut self, id: CaseId, cx: &mut gpui::Context<Self>) {
        let state = &mut self.attention;
        let case = state.board.needs_me.iter().find(|case| case.id == id);
        state.unfolded.extend(case.and_then(Kind::of));
        cx.notify();
    }

    pub fn toggle_old_cases(&mut self, cx: &mut gpui::Context<Self>) {
        self.attention.shows_old_cases ^= true;
        cx.notify();
    }
}

fn folded(cases: &[&CaseRow], unfolded: &[Kind]) -> Vec<NowCase> {
    let kinds: Vec<_> = cases.iter().map(|case| Kind::of(case)).collect();
    let mut lines = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let kind = kinds[index].as_ref();
        let Some(kind) = kind.filter(|kind| !unfolded.contains(kind)) else {
            lines.push(NowCase::Row(case.id));
            continue;
        };
        let is_alike = |other: &&Option<Kind>| other.as_ref() == Some(kind);
        let all = kinds.iter().filter(is_alike).count();
        let above = kinds[..index].iter().filter(is_alike).count();
        if all < MANY || above < SHOWN {
            lines.push(NowCase::Row(case.id));
        } else if above == SHOWN {
            lines.push(NowCase::Alike(case.id, all - SHOWN));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_alerts_are_folded_but_no_ticket_and_no_date() {
        let alert = |id, title: &str| CaseRow {
            title: title.into(),
            due: DueTime::Today,
            ..CaseRow::sample(id)
        };
        let ticket = CaseRow {
            case_number: Some("884102".into()),
            ..alert(6, "[FIRING:1] DiskFull (db-9)")
        };
        let cases = [
            alert(1, "[FIRING:1] DiskFull (db-1)"),
            alert(2, "[FIRING:2] DiskFull (db-2)"),
            alert(3, "The server will be deleted"),
            alert(4, "[FIRING:1] DiskFull (db-3)"),
            alert(5, "[FIRING:1] DiskFull (db-4)"),
            ticket,
        ];
        let cases: Vec<_> = cases.iter().collect();
        let row = |id| NowCase::Row(CaseId(id));

        let lines = folded(&cases, &[]);
        let alike = NowCase::Alike(CaseId(4), 2);
        assert_eq!(lines, [row(1), row(2), row(3), alike, row(6)]);

        let unfolded: Vec<_> = Kind::of(cases[0]).into_iter().collect();
        assert_eq!(
            folded(&cases, &unfolded),
            (1..=6).map(row).collect::<Vec<_>>()
        );
        assert_eq!(
            folded(&cases[..4], &[]),
            (1..=4).map(row).collect::<Vec<_>>()
        );
    }
}
