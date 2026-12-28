mod markers;
mod sections;
mod stance;

use letter_core::SectionKind;

pub(crate) use self::{sections::sections, stance::Stance};

/// A reply split into what its author wrote and what they quoted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyText {
    pub fresh: String,
    pub quoted: String,
}

impl ReplyText {
    /// Cuts off the quote at the end. Quotes with answers below them and
    /// forwarded messages stay where they are.
    pub fn split(body: &str) -> Self {
        let cut = sections(body, &[], Stance::Reply)
            .last()
            .filter(|last| last.kind == SectionKind::Quoted)
            .map_or(body.len(), |last| last.start);
        let (fresh, quoted) = body.split_at_checked(cut).unwrap_or((body, ""));
        // A message that is all quote is shown whole rather than empty.
        if fresh.trim().is_empty() {
            return Self {
                fresh: body.trim().to_owned(),
                quoted: String::new(),
            };
        }
        Self {
            fresh: fresh.trim().to_owned(),
            quoted: quoted.trim().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_the_quoted_tail_in_every_language() {
        for (body, fresh) in [
            (
                "Works for me.\n\nOn Mon, 3 Mar 2026, Ann\n<ann@example.com> wrote:\n> Friday?",
                "Works for me.",
            ),
            (
                "Давай в пятницу\n\n3 марта Анна пишет:\n> Когда?",
                "Давай в пятницу",
            ),
            (
                "Так.\nпн, 3 бер. 2026 р. Анна <a@example.com> пише:\n> Коли?",
                "Так.",
            ),
            (
                "Ano.\n\npo 3. 3. 2026 v 9:10 odesílatel Anna <a@example.com> napsal:\n\n> Kdy?",
                "Ano.",
            ),
            (
                "Ano.\n\n---------- Původní e-mail ----------\nOd: Anna\nDatum: 3. 3. 2026\nKdy?",
                "Ano.",
            ),
            (
                "Добре.\n\nВід: Анна\nНадіслано: 3 березня\nКому: Богдан\nТема: Зустріч\n\nКоли?",
                "Добре.",
            ),
        ] {
            assert_eq!(ReplyText::split(body).fresh, fresh);
        }
    }

    #[test]
    fn keeps_answers_written_between_quotes() {
        let interleaved = "> Friday?\nYes.\n> Where?\nThe office.";

        let split = ReplyText::split(interleaved);

        assert_eq!(split.fresh, interleaved);
        assert_eq!(split.quoted, "");
    }
}
