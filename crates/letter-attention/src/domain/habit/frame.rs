//! Whether a notice is one of the usual ones, for a sender with few mails.
//!
//! `Manner` needs five mails, and a monthly bill needs half a year for that. Two
//! or three show less, so much more is asked here: all of the text is known, or
//! what is new stands where each earlier mail had something else, and is a name,
//! a value or the same sentence with another name in it.

use std::{collections::HashSet, ops::Range};

use super::{
    Form, Habit,
    filling::{Place, has_form_of, hashes},
};
use crate::model::{
    facts::Facts,
    text::{TextPrint, Unit},
};

/// So many earlier mails must have a unit that belongs to the frame.
const FRAME_MAILS: u32 = 2;
/// So many different fillings show that a place changes.
const FEW_FILLINGS: usize = 2;
/// Words that a filling may have beyond the richest known one.
const MORE_WORDS: u32 = 1;
/// More words are a sentence and need the form of an earlier one.
const WORDS_OF_A_NAME: u32 = 3;
/// One of so many units may be new at most.
const FRAME_SHARE: usize = 3;

impl Habit {
    /// Whether the sender wrote this before, but for names and values.
    pub fn knows_text(&self, facts: &Facts) -> bool {
        let mut prints = facts.prints.iter();
        !facts.prints.is_empty()
            && prints.all(|print| Form::new(&self.texts, &[], print.part).knows_text(print))
    }
}

impl Form<'_> {
    fn knows_text(&self, print: &TextPrint) -> bool {
        if print.units.is_empty() || !print.is_complete || self.has_new_parts(print) {
            return false;
        }
        let mut units = print.units.iter();
        let is_known = units.all(|unit| self.mails_with(*unit) > 0) || self.fills_the_frame(print);
        is_known && !self.lacks_a_part(print)
    }

    /// The backup of the shop is no longer in the report: no word of that is new,
    /// and it is news all the same.
    fn lacks_a_part(&self, print: &TextPrint) -> bool {
        let alike: Vec<_> = self
            .texts
            .iter()
            .map(|(text, _)| *text)
            .filter(|text| text.subject_mask == print.subject_mask)
            .collect();
        let Some((first, others)) = alike.split_first() else {
            return false;
        };
        let has = |text: &TextPrint, unit: &Unit| text.units.iter().any(|it| it.0 == unit.0);
        let is_steady = |unit: &&Unit| others.iter().all(|text| has(text, unit));
        let mut steady = first.units.iter().filter(is_steady);
        let is_shorter = alike
            .iter()
            .all(|text| text.units.len() > print.units.len());
        is_shorter || steady.any(|unit| !has(print, unit))
    }

    fn mails_with(&self, unit: Unit) -> u32 {
        self.seen.get(&unit.0).copied().unwrap_or_default()
    }

    fn fills_the_frame(&self, print: &TextPrint) -> bool {
        let units = &print.units;
        let is_frame = |unit: &Unit| self.mails_with(*unit) >= FRAME_MAILS;
        let new = units.iter().filter(|unit| !is_frame(unit)).count();
        let asks_anew = print.asking.iter().any(|at| {
            let unit = usize::try_from(*at).ok().and_then(|at| units.get(at));
            unit.is_none_or(|unit| !is_frame(unit))
        });
        if asks_anew || new * FRAME_SHARE > units.len() {
            return false;
        }
        let mut at = 0;
        while at < units.len() {
            if is_frame(&units[at]) {
                at += 1;
                continue;
            }
            let rest = units[at..].iter();
            let end = at + rest.take_while(|unit| !is_frame(unit)).count();
            if !self.is_usual_filling(units, at..end) {
                return false;
            }
            at = end;
        }
        true
    }

    /// Whether nearly every earlier mail had something else of this kind here. A
    /// place that always held the same is a state, and a change of it is news.
    fn is_usual_filling(&self, units: &[Unit], run: Range<usize>) -> bool {
        let place = Place {
            before: run.start.checked_sub(1).map(|at| units[at]),
            after: units.get(run.end).copied(),
        };
        let filling = &units[run];
        let known: Vec<(&[Unit], u32)> = self
            .texts
            .iter()
            .filter_map(|(print, count)| Some((place.filling_of(&print.units)?, *count)))
            .collect();
        let mails: u32 = known.iter().map(|(_, count)| count).sum();
        let kinds: HashSet<Vec<u32>> = known.iter().map(|(units, _)| hashes(units)).collect();
        let changes = u32::try_from(kinds.len()).is_ok_and(|kinds| mails < kinds * 2);
        if kinds.len() < FEW_FILLINGS || !changes {
            return false;
        }
        let words = |units: &[Unit]| units.iter().map(|unit| unit.1.count_ones()).sum::<u32>();
        let mut known = known.iter().map(|(units, _)| *units);
        let richest = known.clone().map(words).max().unwrap_or_default();
        let longest = known.clone().map(<[Unit]>::len).max().unwrap_or_default();
        filling.len() <= longest
            && words(filling) <= richest + MORE_WORDS
            && (words(filling) <= WORDS_OF_A_NAME || known.any(|units| has_form_of(units, filling)))
    }
}
