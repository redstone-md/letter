//! The word lists that a phrase may name.

use std::{collections::BTreeMap, fmt};

use super::fold::fold;
use crate::domain::demand::{Head, Packs};

/// One bit for each language.
pub(crate) type Languages = u64;

pub(crate) const EVERY_LANGUAGE: Languages = Languages::MAX;

/// A list of `CodeWords`, or the weekdays, with the words of all languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum List {
    Code,
    SignIn,
    Whole,
    Pin,
    Behind,
    Password,
    Your,
    Is,
    Other,
    /// A locker, a till or a discount.
    Place,
    /// A locker alone.
    Pickup,
    /// A till alone.
    Till,
    Discount,
    Redeem,
    Access,
    /// Also the events.
    Lasting,
    /// A stay, a meeting or an exam.
    Event,
    Told,
    Typing,
    Card,
    Sent,
    Valid,
    Enter,
    Copy,
    Page,
    Digits,
    Number,
    Filler,
    Account,
    Figure,
    /// A request, a case or the name of a user.
    Record,
    /// That a password is to be a new one.
    Renew,
    Weekday,
    Purchase,
}

/// Private signs, which no mail means: the first list, and what follows it so
/// that no two lists melt into one class of signs.
const FIRST: u32 = 0xE000;
pub(super) const END: char = '\u{F8FF}';

impl List {
    pub const ALL: [Self; 34] = [
        Self::Code,
        Self::SignIn,
        Self::Whole,
        Self::Pin,
        Self::Behind,
        Self::Password,
        Self::Your,
        Self::Is,
        Self::Other,
        Self::Place,
        Self::Pickup,
        Self::Till,
        Self::Discount,
        Self::Redeem,
        Self::Access,
        Self::Lasting,
        Self::Event,
        Self::Told,
        Self::Typing,
        Self::Card,
        Self::Sent,
        Self::Valid,
        Self::Enter,
        Self::Copy,
        Self::Page,
        Self::Digits,
        Self::Number,
        Self::Filler,
        Self::Account,
        Self::Figure,
        Self::Record,
        Self::Renew,
        Self::Weekday,
        Self::Purchase,
    ];

    fn of(self, head: &Head) -> [&[String]; 3] {
        let words = &head.code;
        let one = match self {
            Self::Code => &words.code,
            Self::SignIn => &words.sign_in,
            Self::Whole => &words.whole,
            Self::Pin => &words.pin,
            Self::Behind => &words.behind,
            Self::Password => &words.password,
            Self::Your => &words.your,
            Self::Is => &words.is,
            Self::Other => &words.other,
            Self::Place => return [&words.pickup, &words.till, &words.discount],
            Self::Pickup => &words.pickup,
            Self::Till => &words.till,
            Self::Discount => &words.discount,
            Self::Redeem => &words.redeem,
            Self::Access => &words.access,
            Self::Lasting => return [&words.lasting, &words.event, &[]],
            Self::Event => &words.event,
            Self::Told => &words.told,
            Self::Typing => &words.typing,
            Self::Card => &words.card,
            Self::Sent => &words.sent,
            Self::Valid => &words.valid,
            Self::Enter => &words.enter,
            Self::Copy => &words.copy,
            Self::Page => &words.page,
            Self::Digits => &words.digits,
            Self::Number => &words.number,
            Self::Filler => &words.filler,
            Self::Account => &words.account,
            Self::Figure => &words.figure,
            Self::Record => &words.record,
            Self::Renew => &words.renew,
            Self::Weekday => &head.weekdays,
            Self::Purchase => &words.purchase,
        };
        [one, &[], &[]]
    }

    pub(super) fn from_sign(sign: char) -> Option<Self> {
        let index = u32::from(sign).checked_sub(FIRST)?;
        Self::ALL.get(index as usize).copied()
    }

    /// How the list stands in a pattern.
    pub fn pattern(self) -> String {
        let sign = char::from_u32(FIRST + self as u32).expect("a private sign");
        format!("(?:{sign}{END})")
    }

    /// Its words in the order in which a pattern tries them: first those with any
    /// ending, then the whole ones.
    pub(super) fn words(self) -> Vec<Word> {
        let mut known: BTreeMap<(bool, &str), Languages> = BTreeMap::new();
        let packs = Packs::shared();
        for (index, (_, head)) in packs.heads().enumerate() {
            for word in self.of(head).into_iter().flatten() {
                *known.entry((!word.ends_with('*'), word)).or_default() |= 1 << index;
            }
        }
        let written = known.into_iter().flat_map(|((is_whole, word), languages)| {
            let written = choices(word.trim_end_matches('*'));
            written.into_iter().map(move |text| Word {
                text: text.chars().map(fold).collect(),
                has_ending: !is_whole,
                languages,
            })
        });
        written.collect()
    }

    /// The same as a regular expression.
    #[cfg(test)]
    pub fn written_out(self) -> String {
        let words = self.words().into_iter().map(|word| {
            let ending = if word.has_ending { r"\w*" } else { "" };
            format!("{}{ending}", regex::escape(&word.text))
        });
        format!("(?i:{})", words.collect::<Vec<_>>().join("|"))
    }
}

impl fmt::Display for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.pattern())
    }
}

#[derive(Debug)]
pub(super) struct Word {
    /// In small letters.
    pub text: String,
    /// Any ending belongs to it.
    pub has_ending: bool,
    pub languages: Languages,
}

/// "(confirm|verify) email": each of the wordings.
fn choices(word: &str) -> Vec<String> {
    let mut written = vec![String::new()];
    let mut rest = word;
    while let Some((before, choice)) = rest.split_once('(') {
        let (choice, behind) = choice.split_once(')').expect("a choice ends");
        written = written
            .iter()
            .flat_map(|start| {
                choice
                    .split('|')
                    .map(move |one| format!("{start}{before}{one}"))
            })
            .collect();
        rest = behind;
    }
    assert!(
        !written[0].contains('*') && !rest.contains(['*', '|']),
        "{word}"
    );
    written.into_iter().map(|start| start + rest).collect()
}
