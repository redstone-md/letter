use chrono::{DateTime, Datelike, Local, Locale, Utc};

/// Formats dates the way mail lists do: the closer, the more precise.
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

    pub fn day(&self) -> String {
        self.format("%-d %B")
    }

    pub fn time(&self) -> String {
        self.format("%H:%M")
    }

    fn format(&self, pattern: &str) -> String {
        let locale = if &*rust_i18n::locale() == "ru" {
            Locale::ru_RU
        } else {
            Locale::en_GB
        };
        self.0.format_localized(pattern, locale).to_string()
    }
}
