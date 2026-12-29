//! How a sender usually writes, and whether a mail breaks with it.
//!
//! No word list knows every way to say "come at once". But most senders of
//! notices repeat themselves: every unit of their mail was seen before, or
//! stands in a place that is filled anew each time, such as a name or a list
//! of goods. When such a sender writes something else, that is news, whatever
//! the words. Whoever writes something new each time has no such habit, and
//! there only the words can tell.
//!
//! The habit is learnt from confirmed mail alone, see `TextPrint::units`.

mod filling;
mod routine;

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use letter_core::{AlternativeKind, PortError};

use self::filling::{Filling, Place, fits, has_form_of, hashes};

use crate::{
    model::{
        evidence::Evidence,
        facts::{Facts, MailKind},
        history::{SenderHistory, TextHistory},
        parties::Party,
        text::{TextPrint, Unit},
    },
    ports::history::History,
};

/// Earlier texts of the sender that are compared.
const MOST_TEXTS: usize = 100;
/// Fewer mails show no habit.
const ENOUGH_MAILS: u32 = 5;
/// So many different fillings prove that a place is filled anew each time.
/// States such as "passed" and "queued" are fewer.
const ENOUGH_FILLINGS: usize = 5;
/// Of three mails, two have to be usual ones.
const USUAL: (u32, u32) = (2, 3);
/// So many known units may belong to a filling.
const MOST_WIDER: usize = 4;

/// What the habit of the sender says about one mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Manner {
    /// Too little mail, or a sender who writes something new each time.
    Unknown,
    /// Nothing in it is new but what always is. `asks_anew` tells whether a
    /// question, a date or a loss stands in the changing part, and
    /// `says_anew` whether that part asks for something or is a sentence of its
    /// own, not a name or an amount in a sentence that stays.
    Usual { asks_anew: bool, says_anew: bool },
    /// The sender repeats himself, and this he never wrote.
    Surprising,
}

/// Earlier confirmed mail of one sender.
#[derive(Default)]
pub(crate) struct Habit {
    pub texts: Vec<TextHistory>,
}

impl Habit {
    pub fn of(
        evidence: &Evidence,
        facts: &Facts,
        history: &dyn History,
    ) -> Result<Self, PortError> {
        // Whoever has only an address is judged by his words.
        if matches!(facts.sender.party, Party::Person(_)) {
            return Ok(Self::default());
        }
        let party = &facts.sender.party;
        let texts = history.texts_of(party, evidence.seen_from(), MOST_TEXTS)?;
        Ok(Self { texts })
    }

    pub fn manner(&self, facts: &Facts) -> Manner {
        self.manner_beside(facts, &[])
    }

    /// The same when the user said of these texts that they may pass.
    pub fn manner_beside(&self, facts: &Facts, settled: &[TextPrint]) -> Manner {
        let (mut asks_anew, mut says_anew) = (false, false);
        let mut is_known = !facts.prints.is_empty();
        for print in &facts.prints {
            let form = Form::new(&self.texts, settled, print.part);
            match form.manner(print) {
                Manner::Surprising => return Manner::Surprising,
                Manner::Unknown => is_known = false,
                Manner::Usual {
                    asks_anew: asks,
                    says_anew: says,
                } => {
                    asks_anew |= asks;
                    says_anew |= says;
                }
            }
        }
        says_anew |= asks_anew;
        // Two people may ask the same, and both wait for an answer.
        asks_anew |= facts.kind == MailKind::Person;
        if is_known {
            Manner::Usual {
                asks_anew,
                says_anew,
            }
        } else {
            Manner::Unknown
        }
    }
}

/// The plain or the HTML parts of the earlier mail.
struct Form<'a> {
    texts: Vec<(&'a TextPrint, u32)>,
    /// In how many mails each unit stood.
    seen: HashMap<u32, u32>,
}

impl<'a> Form<'a> {
    fn new(texts: &'a [TextHistory], settled: &'a [TextPrint], part: AlternativeKind) -> Self {
        let earlier = texts.iter().map(|text| (&text.print, text.count));
        // A decision counts as much as repetition.
        let settled = settled.iter().map(|it| (it, SenderHistory::ENOUGH_MAILS));
        let texts: Vec<_> = earlier
            .chain(settled)
            .filter(|(print, _)| print.part == part && !print.units.is_empty())
            .collect();
        let mut seen = HashMap::new();
        for (print, count) in &texts {
            let units: HashSet<_> = print.units.iter().map(|unit| unit.0).collect();
            for unit in units {
                *seen.entry(unit).or_default() += count;
            }
        }
        Self { texts, seen }
    }

    fn manner(&self, print: &TextPrint) -> Manner {
        let mails: u32 = self.texts.iter().map(|(_, count)| count).sum();
        if mails < ENOUGH_MAILS || print.units.is_empty() || !print.is_complete {
            return Manner::Unknown;
        }
        let filled = self.explain(&print.units);
        if let Some(says_anew) = filled
            && !self.has_new_parts(print)
        {
            let is_new = |at: &u32| {
                let unit = usize::try_from(*at).ok().and_then(|at| print.units.get(at));
                unit.is_none_or(|unit| !self.knows(*unit))
            };
            let asks_anew = print.asking.iter().any(is_new);
            return Manner::Usual {
                asks_anew,
                says_anew,
            };
        }
        if self.is_steady(print) {
            Manner::Surprising
        } else {
            Manner::Unknown
        }
    }

    /// A file, a picture or a link to a place that the sender never used can say
    /// what the text does not, unless he uses others each time.
    fn has_new_parts(&self, print: &TextPrint) -> bool {
        let is_new = |parts: fn(&TextPrint) -> Vec<&str>| {
            let earlier = self.texts.iter().flat_map(|(text, _)| parts(text));
            let known: HashSet<&str> = earlier.collect();
            known.len() < ENOUGH_FILLINGS && parts(print).iter().any(|part| !known.contains(part))
        };
        is_new(|text| text.file_types.iter().map(String::as_str).collect())
            || is_new(|text| text.link_domains.iter().map(String::as_str).collect())
            || is_new(|text| text.pictures.iter().map(|it| it.0.as_str()).collect())
    }

    /// Whether most mail like this one says nothing new. Mail with the same
    /// subject tells it best: a shop has notices as well as a newsletter.
    fn is_steady(&self, print: &TextPrint) -> bool {
        let mails =
            |texts: &[&(&TextPrint, u32)]| texts.iter().map(|(_, count)| count).sum::<u32>();
        let alike = self.texts.iter();
        let alike: Vec<_> = alike
            .filter(|(text, _)| text.subject_mask == print.subject_mask)
            .collect();
        let compared = if mails(&alike) >= ENOUGH_MAILS {
            alike
        } else {
            self.texts.iter().collect()
        };
        let usual = compared.iter().copied();
        let usual: Vec<_> = usual
            .filter(|(text, _)| self.explain(&text.units).is_some())
            .collect();
        mails(&usual) * USUAL.1 >= mails(&compared) * USUAL.0
    }

    fn knows(&self, unit: Unit) -> bool {
        let count = self.seen.get(&unit.0).copied().unwrap_or_default();
        count >= SenderHistory::ENOUGH_MAILS
    }

    /// Whether every unit is known or fills a place that always changes, and if
    /// so, whether one of these fillings is a sentence like none before.
    fn explain(&self, units: &[Unit]) -> Option<bool> {
        let mut says_anew = false;
        let mut at = 0;
        while at < units.len() {
            if self.knows(units[at]) {
                at += 1;
                continue;
            }
            let rest = units[at..].iter();
            let end = at + rest.take_while(|unit| !self.knows(**unit)).count();
            says_anew |= self.fill(units, at..end)? == Filling::Sentence;
            at = end;
        }
        Some(says_anew)
    }

    /// The nearest known units enclose the place. Where one of them is itself a
    /// filling that came back, such as the name of a regular customer, too few
    /// mails have it to tell anything, and the next ones enclose the place.
    /// Nothing if the place never held anything of this kind.
    fn fill(&self, units: &[Unit], run: Range<usize>) -> Option<Filling> {
        for wider in 0..=MOST_WIDER {
            for left in 0..=wider {
                let Some(start) = run.start.checked_sub(left) else {
                    continue;
                };
                let end = run.end + (wider - left);
                if end > units.len() {
                    continue;
                }
                let place = Place {
                    before: start.checked_sub(1).map(|at| units[at]),
                    after: units.get(end).copied(),
                };
                if let Some(filling) = self.judge(&place, &units[start..end]) {
                    return filling;
                }
            }
        }
        None
    }

    /// Nothing if too few mails have this place, and nothing inside if they had
    /// something else in it.
    fn judge(&self, place: &Place, filling: &[Unit]) -> Option<Option<Filling>> {
        let fillings = self.texts.iter().filter_map(|(print, count)| {
            place
                .filling_of(&print.units)
                .map(|filling| (filling, *count))
        });
        let fillings: Vec<_> = fillings.collect();
        let mails: u32 = fillings.iter().map(|(_, count)| count).sum();
        let kinds: HashSet<Vec<u32>> = fillings.iter().map(|(known, _)| hashes(known)).collect();
        if kinds.len() < ENOUGH_FILLINGS {
            // "passed" and "queued" come again and again.
            let kinds = u32::try_from(kinds.len()).unwrap_or(u32::MAX);
            let are_states = mails >= kinds.saturating_mul(ENOUGH_MAILS);
            return (mails > 0 && are_states).then_some(None);
        }
        // Where most mails bring something else, everything is a filling. Else
        // what consists of known units alone is another notice, except for the
        // one value of a label.
        let kinds = u32::try_from(kinds.len()).unwrap_or(u32::MAX);
        let changes = mails < kinds.saturating_mul(SenderHistory::ENOUGH_MAILS);
        let is_value = place.before.is_some_and(Unit::is_label);
        let known = fillings.iter().map(|(known, _)| *known);
        let is_free = |known: &&[Unit]| {
            changes || (is_value && known.len() == 1) || known.iter().any(|unit| !self.knows(*unit))
        };
        let free: Vec<_> = known.clone().filter(is_free).collect();
        // A payer who pays every month becomes known. "Ivo Hrubý paid you" is
        // a filling all the same, because the others have the same form.
        let form: Vec<_> = known.filter(|known| has_form_of(known, filling)).collect();
        if fits(&form, filling) {
            return Some(Some(Filling::Known));
        }
        Some(fits(&free, filling).then(|| Filling::of(filling)))
    }
}
