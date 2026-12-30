//! Whether a mail is one of those that its sender sends again and again.
//!
//! `Manner` says that a mail is written like the others. That is enough where
//! the words were read, and too little where they may have missed something: a
//! new name in a known place may be the child of the user, and two free words
//! in the daily note of a nursing home may be the worst news. So here each line
//! must have come before, and nothing may be missing.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};

use super::{Form, Habit};
use crate::model::{
    facts::Facts,
    history::{SenderHistory, TextHistory},
    text::{TextKey, TextPrint, Unit},
};

/// "Freezer: warm" comes too seldom to be usual if more than this many mails
/// with the same subject came for each one that says it.
const RARE: u32 = 4;

/// The earlier mails that a mail is compared with.
struct Earlier<'a> {
    all: Vec<&'a TextHistory>,
    /// Those with the same subject.
    alike: Vec<&'a TextHistory>,
}

impl Habit {
    /// The earlier texts that show a mail to be usual, if all of it is: each
    /// line came often enough and for long enough, but for numbers and dates,
    /// and none of them is an exception among notices with the same subject.
    pub fn routine(&self, facts: &Facts, at: DateTime<Utc>) -> Option<Vec<TextKey>> {
        let mut witnesses = BTreeSet::new();
        for print in &facts.prints {
            let earlier = Earlier::new(&self.texts, print);
            let has_news = !print.is_complete
                || print.units.is_empty()
                || !print.units.iter().all(|unit| earlier.knows(*unit, at))
                || earlier.lacks_a_line(print)
                || Form::new(&self.texts, &[], print.part).has_new_parts(print);
            if has_news {
                return None;
            }
            witnesses.extend(earlier.nearest(print));
        }
        (!witnesses.is_empty()).then(|| witnesses.into_iter().collect())
    }
}

impl<'a> Earlier<'a> {
    fn new(texts: &'a [TextHistory], print: &TextPrint) -> Self {
        let all = texts.iter().filter(|text| text.print.part == print.part);
        let all: Vec<_> = all.collect();
        let alike = all.iter().copied();
        let alike = alike.filter(|text| text.print.subject_mask == print.subject_mask);
        Self {
            alike: alike.collect(),
            all,
        }
    }

    fn knows(&self, unit: Unit, at: DateTime<Utc>) -> bool {
        let with = || self.all.iter().filter(|text| has(&text.print, unit));
        let first = with().map(|text| text.first_seen).min();
        let is_old = first.is_some_and(|first| at - first >= SenderHistory::ENOUGH_TIME);
        let same = self.alike.iter().filter(|text| has(&text.print, unit));
        is_old
            && mails(with()) >= SenderHistory::ENOUGH_MAILS
            && mails(same).saturating_mul(RARE) >= mails(self.alike.iter())
    }

    /// The backup of the shop is no longer in the report: no word of that is new,
    /// and it is news all the same.
    fn lacks_a_line(&self, print: &TextPrint) -> bool {
        let Some((first, others)) = self.alike.split_first() else {
            return true;
        };
        let is_steady = |unit: &&Unit| others.iter().all(|text| has(&text.print, **unit));
        let mut steady = first.print.units.iter().filter(is_steady);
        // A report that is hardly ever so short has left something out, also
        // where that line reads differently each time.
        let as_short = self.alike.iter();
        let as_short = as_short.filter(|text| text.print.units.len() <= print.units.len());
        mails(as_short).saturating_mul(RARE) < mails(self.alike.iter())
            || steady.any(|unit| !has(print, *unit))
    }

    /// The texts with the line of the mail that came least often. What became
    /// of them tells whether that line ever mattered.
    fn nearest(&self, print: &TextPrint) -> Vec<TextKey> {
        let count = |unit: &Unit| mails(self.all.iter().filter(|text| has(&text.print, *unit)));
        let least = print.units.iter().map(count).min().unwrap_or_default();
        let rare: Vec<_> = print.units.iter().filter(|it| count(it) == least).collect();
        let near = self.all.iter();
        near.filter(|text| rare.iter().any(|unit| has(&text.print, **unit)))
            .map(|text| text.print.key.clone())
            .collect()
    }
}

fn has(print: &TextPrint, unit: Unit) -> bool {
    print.units.iter().any(|known| known.0 == unit.0)
}

fn mails<'t>(texts: impl Iterator<Item = &'t &'t TextHistory>) -> u32 {
    texts.map(|text| text.count).sum()
}
