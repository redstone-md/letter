//! Prints what the interface writes in each language, for translators.
//!
//! `cargo run -p letter-language --example rules -- de fr`

use chrono::NaiveDate;
use letter_language::{Language, Shape};

const SHAPES: [Shape; 17] = [
    Shape::Time,
    Shape::Weekday,
    Shape::WeekdayTime,
    Shape::ShortDay,
    Shape::ShortDate,
    Shape::Day,
    Shape::Date,
    Shape::DateTime,
    Shape::WeekdayDay,
    Shape::WeekdayDayTime,
    Shape::ShortWeekdayDate,
    Shape::ShortWeekdayDayTime,
    Shape::ShortWeekdayDateTime,
    Shape::Year,
    Shape::WholeWeekday,
    Shape::Month,
    Shape::ShortMonth,
];

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let at = NaiveDate::from_ymd_opt(2026, 12, 28).and_then(|day| day.and_hms_opt(14, 5, 0));
    let at = at.expect("a moment");
    for language in Language::all() {
        if !wanted.is_empty() && !wanted.iter().any(|tag| tag == language.tag()) {
            continue;
        }
        let rules = language.rules();
        println!("\n{} — {}", language.tag(), language.name());
        for shape in SHAPES {
            println!("  {:<22} {}", format!("{shape:?}"), rules.date(shape, at));
        }
        println!(
            "  numbers  {}  {}",
            rules.number(1_120_341),
            rules.decimal(1.5)
        );
        println!("  list     {}", rules.list(["A", "B", "C"]));
        let mut forms: Vec<(&str, Vec<u64>)> = Vec::new();
        for number in 0..=130 {
            let form = rules.plural(number);
            match forms.iter_mut().find(|(known, _)| *known == form) {
                Some((_, numbers)) => numbers.push(number),
                None => forms.push((form, vec![number])),
            }
        }
        for (form, numbers) in forms {
            let first: Vec<String> = numbers.iter().take(8).map(u64::to_string).collect();
            println!("  {form:<8} {}", first.join(", "));
        }
    }
}
