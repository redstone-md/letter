//! The lines above a quoted or forwarded mail. They are read by whoever wrote
//! that mail, so they are in its language and not in that of this program.

use letter_core::MessageContent;
use letter_mail::{Address, Message};
use rust_i18n::t;

use crate::shared::dates::DateLabel;

/// With fewer letters nothing is certain.
const FEWEST: usize = 20;
const LOOKED_AT: usize = 4_000;

/// One of the languages that these lines exist in. Any other one gets English.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HeadLanguage(&'static str);

impl HeadLanguage {
    const RUSSIAN: Self = Self("ru");
    const ENGLISH: Self = Self("en");

    pub(super) fn of(subject: &str, text: &str) -> Self {
        let own = text.lines().filter(|line| !line.starts_with('>'));
        let signs = subject.chars().chain(own.flat_map(str::chars));
        let letters = signs.filter(|sign| sign.is_alphabetic()).take(LOOKED_AT);
        let letters: Vec<_> = letters.flat_map(char::to_lowercase).collect();
        if letters.len() < FEWEST {
            let is_russian = &*rust_i18n::locale() == "ru";
            return if is_russian {
                Self::RUSSIAN
            } else {
                Self::ENGLISH
            };
        }
        let russian = letters
            .iter()
            .filter(|sign| matches!(sign, 'а'..='я' | 'ё'));
        let is_other = letters.iter().any(|sign| "іїєґў".contains(*sign));
        if russian.count() * 2 > letters.len() && !is_other {
            Self::RUSSIAN
        } else {
            Self::ENGLISH
        }
    }
}

/// `28 December 2026, 09:14, Ann <ann@example.org>:`
pub(super) fn above_quote(message: &Message) -> String {
    let HeadLanguage(locale) = HeadLanguage::of(&message.subject, &message.body);
    let when = DateLabel::new(message.sent_at).in_full_in(locale);
    let who = message.from.typed();
    t!(
        "compose.they_wrote",
        locale = locale,
        when = when,
        who = who
    )
    .into_owned()
}

/// From, to, date and subject, as the user would write them above a copy.
pub(super) fn above_forwarded(content: &MessageContent, text: &str) -> String {
    let HeadLanguage(locale) = HeadLanguage::of(&content.subject, text);
    let names = |people: &[Address]| {
        let people: Vec<_> = people.iter().map(Address::typed).collect();
        people.join(", ")
    };
    let date = content.written_at;
    let date = date.map(|at| DateLabel::new(at).in_full_in(locale));
    let lines = [
        ("from", names(&content.from)),
        ("to", names(&content.to)),
        ("cc", names(&content.cc)),
        ("date", date.unwrap_or_default()),
        ("subject", content.subject.clone()),
    ];
    let lines = lines.into_iter().filter(|(_, words)| !words.is_empty());
    let lines: Vec<_> = lines
        .map(|(name, words)| {
            let name = t!(format!("compose.head.{name}"), locale = locale);
            format!("{name}: {words}")
        })
        .collect();
    let title = t!("compose.head.title", locale = locale);
    format!("{title}\n{}", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_is_in_the_language_of_its_mail() {
        let of = |text| HeadLanguage::of("Re: 192.0.2.7", text);
        let english = "Your server was moved to another rack last night.";
        assert_eq!(of(english), HeadLanguage::ENGLISH);
        let russian = "Ваш сервер перенесли ночью в другую стойку.";
        assert_eq!(of(russian), HeadLanguage::RUSSIAN);
        let quoting = format!("{english}\n> {russian}\n> {russian}");
        assert_eq!(of(&quoting), HeadLanguage::ENGLISH);
        let ukrainian = "Ваш сервер перенесли вночі до іншої стійки.";
        assert_eq!(of(ukrainian), HeadLanguage::ENGLISH);
    }
}
