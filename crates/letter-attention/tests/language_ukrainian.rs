//! Ukrainian grammar, and the times of day and case numbers of all languages.

mod language_support;

use chrono::{DateTime, Utc};
use language_support::{corpus::labels, deadlines, local, plain, read};

fn days(text: &str) -> Vec<Option<DateTime<Utc>>> {
    let facts = read(plain("Лист", text));
    deadlines(&facts).iter().map(|found| found.at).collect()
}

fn says(text: &str, label: &str) -> bool {
    labels(&read(plain("Лист", text))).contains(label)
}

#[test]
fn a_refusal_takes_back_only_what_it_denies() {
    for (text, label, is_said) in [
        ("Ми зняли блокування з сервера.", "suspended", false),
        ("Ми ще не зняли блокування з сервера.", "suspended", true),
        ("Штраф сплачено.", "legal", false),
        ("Штраф не сплачено.", "legal", true),
        ("Заборгованість становить 0,00 грн.", "overdue", false),
        ("Заборгованість становить 0,45 грн.", "overdue", true),
        ("Заборгованість становить 10,00 грн.", "overdue", true),
        ("Відпочивайте, зі святами!", "ask", false),
        ("Гроші надійдуть після сплати.", "ask", false),
        ("Самі бачите, яка погода.", "ask", false),
        ("Інакше ви втратите доступ до сервера.", "suspended", true),
        ("Оплати рахунок, будь ласка.", "ask", true),
        ("Вам слід перезавантажити роутер.", "ask", true),
        ("Вам не потрібно перезавантажувати роутер.", "ask", false),
    ] {
        assert_eq!(says(text, label), is_said, "{text}");
    }
}

#[test]
fn an_evening_belongs_to_the_day_beside_it() {
    for (text, day) in [
        ("Надішліть файл до завтрашнього вечора.", "2026-12-29T23:59"),
        ("Надішліть файл до вечора п'ятниці.", "2027-01-01T23:59"),
        ("Пришлите файл до вечера 5 января.", "2027-01-05T23:59"),
        ("Надішліть файл до вечора.", "2026-12-28T23:59"),
    ] {
        assert_eq!(days(text), [Some(local(day))], "{text}");
    }
}

#[test]
fn opening_hours_and_case_numbers_are_no_deadlines() {
    for text in [
        "Телефонуйте нам щодня з 8:00 до 22:00.",
        "Зателефонуйте, канцелярія працює з понеділка до четверга.",
        "Звоните нам ежедневно с 9:00 до 18:00.",
        "Zavolejte nám denně od 8:00 do 16:00.",
        "Підтвердьте отримання листа у справі 000/1204/26.",
    ] {
        assert_eq!(days(text), [], "{text}");
    }
    for text in [
        "Сервер буде вимкнено з 02:00 до 05:00.",
        "Надішліть звіт до 22:00.",
        "Надішліть звіт до четверга.",
    ] {
        assert!(!days(text).is_empty(), "{text}");
    }
}
