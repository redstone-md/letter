use chrono::{DateTime, Datelike, Local, Locale, NaiveDate, Utc};
use rust_i18n::t;

/// Formats dates the way mail lists do: the closer, the more precise.
#[derive(Debug, Clone, Copy)]
pub struct DateLabel(DateTime<Local>);

impl DateLabel {
    pub fn new(date: DateTime<Utc>) -> Self {
        Self(date.with_timezone(&Local))
    }

    /// `14:05` today, `3 Mar` this year, `3 Mar 2024` before that.
    pub fn short(&self) -> String {
        let today = Local::now().date_naive();
        if self.0.date_naive() == today {
            self.time()
        } else if self.0.year() == today.year() {
            self.format("%-d %b")
        } else {
            self.format("%-d %b %Y")
        }
    }

    pub fn full(&self) -> String {
        self.format("%-d %B %Y, %H:%M")
    }

    /// `Thu`. Russian writes days in lower case.
    pub fn weekday(&self) -> String {
        let name = self.format("%a");
        if is_russian() {
            name.to_lowercase()
        } else {
            name
        }
    }

    /// The heading of a day in a list: `Today, 28 December`.
    pub fn day_heading(&self) -> String {
        let today = Local::now().date_naive();
        let days = (today - self.0.date_naive()).num_days();
        match days {
            0 => t!("due.today", date = self.day()).into_owned(),
            1 => t!("due.yesterday", date = self.day()).into_owned(),
            _ if self.0.year() == today.year() => self.format("%A, %-d %B"),
            _ => self.format("%-d %B %Y"),
        }
    }

    /// The day this date falls on here.
    pub fn date(&self) -> NaiveDate {
        self.0.date_naive()
    }

    /// `Fri, 08:12` within the week, else the date alone.
    pub fn moment(&self) -> String {
        let days = (self.0.date_naive() - Local::now().date_naive()).num_days();
        if (0..7).contains(&days) {
            format!("{}, {}", self.weekday(), self.time())
        } else {
            self.short()
        }
    }

    /// When something comes back: `at 18:00`, `tomorrow, 09:00`, `Mon, 09:00`.
    pub fn return_words(&self) -> String {
        let days = (self.0.date_naive() - Local::now().date_naive()).num_days();
        match days {
            0 => t!("due.at_today", time = self.time()).into_owned(),
            1 => t!("due.at_tomorrow", time = self.time()).into_owned(),
            2..7 => format!("{}, {}", self.weekday(), self.time()),
            _ => self.since(),
        }
    }

    /// `Monday, 28 December`.
    pub fn long_day(&self) -> String {
        self.format("%A, %-d %B")
    }

    /// For "not read since": `3 May`, today the time.
    pub fn since(&self) -> String {
        let today = Local::now().date_naive();
        if self.0.date_naive() == today {
            self.time()
        } else if self.0.year() == today.year() {
            self.day()
        } else {
            self.format("%-d %B %Y")
        }
    }

    pub fn year(&self) -> i32 {
        self.0.year()
    }

    pub fn day(&self) -> String {
        self.format("%-d %B")
    }

    pub fn time(&self) -> String {
        self.format("%H:%M")
    }

    fn format(&self, pattern: &str) -> String {
        let locale = if is_russian() {
            Locale::ru_RU
        } else {
            Locale::en_GB
        };
        self.0.format_localized(pattern, locale).to_string()
    }
}

fn is_russian() -> bool {
    &*rust_i18n::locale() == "ru"
}
