/// A reply split into what its author wrote and what they quoted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyText {
    pub fresh: String,
    pub quoted: String,
}

const ATTRIBUTION_ENDINGS: &[&str] = &["wrote:", "пишет:", "писал:", "писал(а):", "написал:"];
const FORWARD_MARKERS: &[&str] = &["-----original message-----", "-----исходное сообщение-----"];

/// Clients wrap a long "On … wrote:" line over at most this many lines.
const MAX_ATTRIBUTION_LINES: usize = 3;

impl ReplyText {
    pub fn split(body: &str) -> Self {
        let lines: Vec<&str> = body.lines().collect();
        let cut = Self::quote_start(&lines).unwrap_or(lines.len());
        let fresh = lines[..cut].join("\n").trim().to_owned();
        // A message that is all quote is shown whole rather than empty.
        if fresh.is_empty() {
            return Self {
                fresh: body.trim().to_owned(),
                quoted: String::new(),
            };
        }
        Self {
            fresh,
            quoted: lines[cut..].join("\n").trim().to_owned(),
        }
    }

    fn quote_start(lines: &[&str]) -> Option<usize> {
        for (index, line) in lines.iter().enumerate() {
            let line = line.trim();
            let lowered = line.to_lowercase();
            if FORWARD_MARKERS.iter().any(|marker| lowered == *marker) {
                return Some(index);
            }
            if ATTRIBUTION_ENDINGS.iter().any(|end| lowered.ends_with(end))
                && Self::is_followed_by_quote(&lines[index + 1..])
            {
                return Some(Self::attribution_start(lines, index));
            }
            if line.starts_with('>') && Self::is_quote_to_end(&lines[index..]) {
                return Some(index);
            }
        }
        None
    }

    fn is_followed_by_quote(rest: &[&str]) -> bool {
        rest.iter()
            .map(|line| line.trim())
            .find(|line| !line.is_empty())
            .is_some_and(|line| line.starts_with('>'))
    }

    fn is_quote_to_end(rest: &[&str]) -> bool {
        rest.iter()
            .map(|line| line.trim())
            .all(|line| line.is_empty() || line.starts_with('>'))
    }

    fn attribution_start(lines: &[&str], end: usize) -> usize {
        let earliest = end.saturating_sub(MAX_ATTRIBUTION_LINES - 1);
        (earliest..=end)
            .rev()
            .take_while(|index| !lines[*index].trim().is_empty())
            .last()
            .unwrap_or(end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_the_quoted_tail_in_both_languages() {
        let english =
            "Works for me.\n\nOn Mon, 3 Mar 2026, Ann\n<ann@example.com> wrote:\n> Friday?";
        let russian = "Давай в пятницу\n\n3 марта Анна пишет:\n> Когда?";

        assert_eq!(ReplyText::split(english).fresh, "Works for me.");
        assert_eq!(ReplyText::split(russian).fresh, "Давай в пятницу");
    }

    #[test]
    fn keeps_answers_written_between_quotes() {
        let interleaved = "> Friday?\nYes.\n> Where?\nThe office.";

        let split = ReplyText::split(interleaved);

        assert_eq!(split.fresh, interleaved);
        assert_eq!(split.quoted, "");
    }
}
