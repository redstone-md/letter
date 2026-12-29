//! The lines above a quoted or forwarded mail. They are read by whoever wrote
//! that mail, so they are in its language and not in that of this program.

use letter_core::MessageContent;
use letter_language::Language;
use letter_mail::{Address, Message};
use rust_i18n::t;

use crate::shared::{dates::DateLabel, phrase::colon_in};

/// With fewer letters nothing is certain.
const FEWEST: usize = 20;
const LOOKED_AT: usize = 4_000;

/// One of the languages that these lines are written in: Russian where the mail
/// is, else English.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct HeadLanguage(Language);

impl HeadLanguage {
    pub(super) fn of(subject: &str, text: &str) -> Self {
        let own = text.lines().filter(|line| !line.starts_with('>'));
        let signs = subject.chars().chain(own.flat_map(str::chars));
        let letters = signs.filter(|sign| sign.is_alphabetic()).take(LOOKED_AT);
        let letters: Vec<_> = letters.flat_map(char::to_lowercase).collect();
        if letters.len() < FEWEST {
            return Self(
                Some(Language::current())
                    .filter(|it| it.is_ready())
                    .unwrap_or(Language::ENGLISH),
            );
        }
        let russian = letters
            .iter()
            .filter(|sign| matches!(sign, 'а'..='я' | 'ё'));
        let is_other = letters.iter().any(|sign| "іїєґў".contains(*sign));
        if russian.count() * 2 > letters.len() && !is_other {
            Self(Language::RUSSIAN)
        } else {
            Self(Language::ENGLISH)
        }
    }
}

/// `28 December 2026, 09:14, Ann <ann@example.org>:`
pub(super) fn above_quote(message: &Message) -> String {
    let HeadLanguage(language) = HeadLanguage::of(&message.subject, &message.body);
    let when = DateLabel::new(message.sent_at).in_full_in(language);
    let who = message.from.typed();
    t!(
        "compose.they_wrote",
        locale = language.tag(),
        when = when,
        who = who
    )
    .into_owned()
}

/// From, to, date and subject, as the user would write them above a copy.
pub(super) fn above_forwarded(content: &MessageContent, text: &str) -> String {
    let HeadLanguage(language) = HeadLanguage::of(&content.subject, text);
    let names = |people: &[Address]| {
        let people: Vec<_> = people.iter().map(Address::typed).collect();
        people.join(", ")
    };
    let date = content.written_at;
    let date = date.map(|at| DateLabel::new(at).in_full_in(language));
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
            let name = t!(format!("compose.head.{name}"), locale = language.tag());
            colon_in(language, name, words)
        })
        .collect();
    let title = t!("compose.head.title", locale = language.tag());
    format!("{title}\n{}", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_is_in_the_language_of_its_mail() {
        let of = |text| HeadLanguage::of("Re: 192.0.2.7", text);
        let english = "Your server was moved to another rack last night.";
        assert_eq!(of(english), HeadLanguage(Language::ENGLISH));
        let russian = "Ваш сервер перенесли ночью в другую стойку.";
        assert_eq!(of(russian), HeadLanguage(Language::RUSSIAN));
        let quoting = format!("{english}\n> {russian}\n> {russian}");
        assert_eq!(of(&quoting), HeadLanguage(Language::ENGLISH));
        let ukrainian = "Ваш сервер перенесли вночі до іншої стійки.";
        assert_eq!(of(ukrainian), HeadLanguage(Language::ENGLISH));
    }
}
