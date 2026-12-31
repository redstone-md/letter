//! Whether a translation still says the same plain figures. All others are
//! marks when the engine works, see [`super::kept`].

use std::sync::LazyLock;

use regex::{Captures, Regex};

/// Figures of one sentence that are compared. More are a table, not a sentence.
const MOST: usize = 200;

/// A number with the half of the day or the clock behind it.
static FIGURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?P<hour>\d+)(?P<rest>(?:[.,:]\d+)*)",
        r"(?:\s?(?i:(?P<half>[ap])\.?m)\b",
        r"|(?P<word>\s?час(?:ов|а)?)?\s(?P<part>утра|вечера|дня|ночи)\b",
        r"|(?P<clock>\s?(?i:uhr|hod\p{L}*|час\p{L}*|годин\p{L}*|h|heures?|ore|óra\p{L}*))\b",
        r"|(?P<date>\.\s\p{L}))?",
    ))
    .expect("the pattern was tested")
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Hour,
    Day,
    Year,
    Count,
}

struct Figure {
    kind: Kind,
    /// "3 дня" is three days or three in the afternoon.
    meanings: Vec<u32>,
}

/// Each figure must be there once more and none beside them. What is alike,
/// such as two numbers of people, must also be in the same order: a sentence
/// that gives Karel the share of Jana has all its figures.
pub fn are_same(original: &str, translated: &str) -> bool {
    let (Some(original), Some(translated)) = (figures(original), figures(translated)) else {
        return false;
    };
    if original.len() != translated.len() {
        return false;
    }
    let mut free: Vec<_> = original.iter().enumerate().collect();
    let mut last = [None; 4];
    translated.iter().all(|figure| {
        let same = |(_, other): &(usize, &Figure)| {
            let mut meanings = other.meanings.iter();
            meanings.any(|meaning| figure.meanings.contains(meaning))
        };
        let Some(at) = free.iter().position(same) else {
            return false;
        };
        let (index, found) = free.remove(at);
        let before = last[found.kind as usize].replace(index);
        before.is_none_or(|before| before < index)
    })
}

/// `None` when a number has separators: the engine was shown none.
fn figures(text: &str) -> Option<Vec<Figure>> {
    let mut figures = Vec::new();
    for found in FIGURE.captures_iter(text) {
        let number = value(&found["hour"])?;
        let (kind, meanings) = meanings(number, &found);
        figures.push(Figure { kind, meanings });
        match &found["rest"] {
            "" | ":00" => {}
            rest => {
                // "9.30 Uhr" may keep its dot. Other numbers with one are marks.
                let minutes = rest.strip_prefix(':').or(rest.strip_prefix('.'));
                let minutes = minutes.filter(|minutes| minutes.len() == 2)?;
                figures.push(Figure {
                    kind: Kind::Hour,
                    meanings: vec![value(minutes)?],
                });
            }
        }
        if figures.len() > MOST {
            return None;
        }
    }
    Some(figures)
}

/// "01" is 1. More digits than a year has are never shown to the engine.
fn value(digits: &str) -> Option<u32> {
    (digits.len() <= 4).then(|| digits.parse().ok())?
}

fn meanings(number: u32, found: &Captures<'_>) -> (Kind, Vec<u32>) {
    let is = |name: &str| found.name(name).is_some();
    let half = found.name("half").or(found.name("part"));
    if let Some(half) = half.filter(|_| (1..=12).contains(&number)) {
        let is_later = ["p", "P", "вечера", "дня"].contains(&half.as_str());
        // Twelve in the evening is midnight.
        let is_later = is_later && !(number == 12 && half.as_str() == "вечера");
        let hour = number % 12 + if is_later { 12 } else { 0 };
        let is_time = is("half") || is("word") || !found["rest"].is_empty();
        // "3 дня" may say how long. Five days are "5 дней".
        let can_count = !is_time && (2..=4).contains(&number);
        let kind = if can_count { Kind::Count } else { Kind::Hour };
        return (
            kind,
            [Some(hour), can_count.then_some(number)]
                .into_iter()
                .flatten()
                .collect(),
        );
    }
    let kind = match number {
        _ if is("clock") || !found["rest"].is_empty() => Kind::Hour,
        1900..=2099 => Kind::Year,
        _ if is("date") => Kind::Day,
        _ => Kind::Count,
    };
    (kind, vec![number])
}

#[cfg(test)]
mod tests {
    use super::are_same;

    #[test]
    fn figures_may_be_told_another_way() {
        for (original, translated) in [
            ("um 19 Uhr", "at 7 p.m."),
            ("um 19 Uhr", "в 7 часов вечера"),
            ("um 19 Uhr", "в 19:00"),
            ("um 5 Uhr", "в 5 утра"),
            ("в 3 часа дня", "at 3 p.m."),
            ("in 3 Tagen", "через 3 дня"),
            ("za 2 dny", "через 2 дня"),
            ("am 01. Januar 2027", "1 января 2027 года"),
            ("2027. január 15.", "15 января 2027 года"),
            ("Am 3. Mai kamen 5 Gäste", "5 гостей пришли 3 мая"),
            ("um 9.30 Uhr", "at 9:30 a.m."),
        ] {
            assert!(are_same(original, translated), "{translated}");
        }
    }

    #[test]
    fn another_figure_or_order_is_not_the_same() {
        for (original, translated) in [
            ("um 19 Uhr", "at 7 a.m."),
            ("bis 12 Uhr", "до 12 вечера"),
            ("in 3 Tagen", "in 13 days"),
            ("in 3 Tagen", "in days"),
            ("in 15 Tagen", "in 1.5 days"),
            ("1950 Kunden", "1,950 customers"),
            ("Karel dostane 50 a Jana 30.", "Karel gets 30 and Jana 50."),
        ] {
            assert!(!are_same(original, translated), "{translated}");
        }
    }
}
