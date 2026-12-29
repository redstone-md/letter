//! How far a decision about a sender reaches.
//!
//! Whoever keeps the mail of an address in the list of all mail has seen what
//! it usually writes. He has said nothing about what it never wrote until then.

use std::collections::HashSet;

use letter_core::PortError;

use crate::{
    domain::habit::{Habit, Manner},
    model::{
        decision::Decision, evidence::Evidence, facts::Facts, history::TextHistory, parties::Party,
        text::TextPrint,
    },
    ports::history::History,
};

/// Earlier texts of a person that are compared.
const MOST_TEXTS: usize = 100;

/// Whether a mail says what its sender had not written when the user decided.
/// A name or an amount in a sentence that stays is nothing new.
pub(super) fn is_beyond(
    decision: &Decision,
    evidence: &Evidence,
    facts: &Facts,
    habit: &Habit,
    history: &dyn History,
) -> Result<bool, PortError> {
    let at = evidence.seen_from();
    let is_settled = Manner::Usual {
        asks_anew: false,
        says_anew: false,
    };
    if at <= decision.at || habit.manner(facts) == is_settled {
        return Ok(false);
    }
    // People have no habit, but some write the same line each time.
    let of_person = match &facts.sender.party {
        Party::Person(_) => history.texts_of(&facts.sender.party, at, MOST_TEXTS)?,
        Party::Organisation(_) => Vec::new(),
    };
    let earlier = habit.texts.iter().chain(&of_person);
    let seen: Vec<_> = earlier
        .filter(|text| text.first_seen <= decision.at)
        .collect();
    let mut prints = facts.prints.iter();
    Ok(facts.prints.is_empty() || prints.any(|print| has_new_line(print, &seen)))
}

fn has_new_line(print: &TextPrint, seen: &[&TextHistory]) -> bool {
    let same_part = seen.iter().filter(|text| text.print.part == print.part);
    let known: HashSet<u32> = same_part
        .flat_map(|text| text.print.units.iter().map(|unit| unit.0))
        .collect();
    !print.is_complete
        || print.units.is_empty()
        || print.units.iter().any(|unit| !known.contains(&unit.0))
}
