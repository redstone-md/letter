use chrono::{
    DateTime, Datelike, Local, Locale, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Utc,
};
use letter_mail::MessageId;
use rust_i18n::t;

/// The day here on which a list shows a message.
pub fn day_of(id: MessageId) -> NaiveDate {
    let moment = id.listed_at().unwrap_or(DateTime::UNIX_EPOCH);
    moment.with_timezone(&Local).date_naive()
}

/// The lowest id that a message of this day can have.
pub fn first_id_of(day: NaiveDate) -> MessageId {
    MessageId::first_of(midnight(day))
}

/// The first moment of a day here. Some days begin at one o'clock.
fn midnight(day: NaiveDate) -> DateTime<Utc> {
    let start = day.and_time(NaiveTime::MIN);
    let here = |time: NaiveDateTime| time.and_local_timezone(Local).earliest();
    let begins = here(start).or_else(|| here(start + TimeDelta::hours(1)));
    begins.map_or_else(|| start.and_utc(), |at| at.to_utc())
}

/// Formats dates the way mail lists do: the closer, the more precise.
#[derive(Debug, Clone, Copy)]
pub struct DateLabel(DateTime<Local>);

impl DateLabel {
    pub fn new(date: DateTime<Utc>) -> Self {
        Self(date.with_timezone(&Local))
    }

    /// The beginning of a day here.
    pub fn of_day(day: NaiveDate) -> Self {
        Self::new(midnight(day))
    }

    /// `dec`, for a scale.
    pub fn month(&self) -> String {
        let name = self.format("%b").to_string();
        name.trim_end_matches('.').chars().take(3).collect()
    }

    /// `Wed 3 Mar 2027`, for a day that is the same in every time zone.
    pub fn whole_day(day: NaiveDate) -> String {
        let noon = day.and_time(NaiveTime::MIN) + TimeDelta::hours(12);
        let here = noon.and_local_timezone(Local).earliest();
        here.map_or_else(
            || day.to_string(),
            |at| {
                let label = Self(at);
                format!("{} {}", label.weekday(), label.format("%-d %b %Y"))
            },
        )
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

    /// `Tue 29 Dec, 06:10`, for a date that must not be mistaken.
    pub fn exact(&self) -> String {
        let is_near = self.0.year() == Local::now().year();
        let day = self.format(if is_near { "%-d %b" } else { "%-d %b %Y" });
        format!("{} {day}, {}", self.weekday(), self.time())
    }

    /// `28 December 2026, 09:14`, for mail that is read elsewhere and later,
    /// by people who read `language`.
    pub fn in_full_in(&self, language: &str) -> String {
        self.format_in("%-d %B %Y, %H:%M", language == "ru")
    }

    /// `29.12.2026 06:10`, for a field in which it is corrected.
    pub fn numeric(&self) -> String {
        self.format("%d.%m.%Y %H:%M")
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

    /// Behind "from": `2021`, or `3 March` within this year.
    pub fn beginning(&self) -> String {
        if self.0.year() == Local::now().year() {
            self.format("%-d %B")
        } else {
            t!("due.year", year = self.0.year()).into_owned()
        }
    }

    /// How far back something goes: `March 2024`, or `10 December` when that is
    /// less than two months ago.
    pub fn reach(&self) -> String {
        if Utc::now() - self.0.to_utc() < TimeDelta::days(60) {
            self.day()
        } else {
            self.format("%B %Y")
        }
    }

    pub fn day(&self) -> String {
        self.format("%-d %B")
    }

    pub fn time(&self) -> String {
        self.format("%H:%M")
    }

    fn format(&self, pattern: &str) -> String {
        self.format_in(pattern, is_russian())
    }

    fn format_in(&self, pattern: &str, is_russian: bool) -> String {
        let locale = if is_russian {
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
