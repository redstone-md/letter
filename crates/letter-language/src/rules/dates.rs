use chrono::{Datelike, NaiveDateTime, Timelike, Weekday};
use icu_calendar::{Gregorian, types::Weekday as IcuWeekday};
use icu_datetime::{
    DateTimeFormatterPreferences, FixedCalendarDateTimeFormatter,
    fieldsets::{E, M, MD, MDE, T, Y, YMD, YMDE, enums::CompositeDateTimeFieldSet},
    input::{Date, DateTime, Time},
    preferences::HourCycle,
};
use icu_locale_core::Locale;

use super::{
    Rules,
    data::{held, provider},
};

/// Every date of Letter is Gregorian, so no other calendar is carried along.
type Formatter = FixedCalendarDateTimeFormatter<Gregorian, CompositeDateTimeFieldSet>;

/// What is said about a moment. The language decides about order and signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// `14:05`
    Time,
    /// `Mon`
    Weekday,
    /// `Mon, 14:05`
    WeekdayTime,
    /// `28 Dec`
    ShortDay,
    /// `28 Dec 2026`
    ShortDate,
    /// `28 December`
    Day,
    /// `28 December 2026`
    Date,
    /// `28 December 2026 at 14:05`
    DateTime,
    /// `Monday 28 December`
    WeekdayDay,
    /// `Monday 28 December at 14:05`
    WeekdayDayTime,
    /// `Mon, 28 Dec 2026`
    ShortWeekdayDate,
    /// `Mon, 28 Dec, 14:05`
    ShortWeekdayDayTime,
    /// `Mon, 28 Dec 2026, 14:05`
    ShortWeekdayDateTime,
    /// `2026`
    Year,
    /// `Monday`
    WholeWeekday,
    /// `December`
    Month,
    /// `Dec`
    ShortMonth,
}

const SHAPES: usize = Shape::ShortMonth as usize + 1;

/// The CLDR lacks some patterns of these languages and lends them the American
/// ones: `Nollaig 28, 2026`.
const LENT: [&str; 3] = ["ga", "lb", "mt"];

pub struct Dates {
    /// One for each shape, in their order.
    formatters: [Formatter; SHAPES],
    is_lent: bool,
}

impl Dates {
    pub fn read(locale: &Locale) -> Self {
        // Fields for times take 24 hours, so all of Letter shows them.
        let mut wishes = DateTimeFormatterPreferences::from(locale);
        wishes.hour_cycle = Some(HourCycle::H23);
        macro_rules! formatters {
            ($($fields:expr),+ $(,)?) => {
                [$(
                    held(FixedCalendarDateTimeFormatter::try_new_with_buffer_provider(
                        provider(), wishes, $fields,
                    ))
                    .cast_into_fset()
                ),+]
            };
        }
        let formatters = formatters![
            T::hm(),
            E::short(),
            E::short().with_time_hm(),
            MD::medium(),
            YMD::medium(),
            MD::long(),
            YMD::long(),
            YMD::long().with_time_hm(),
            MDE::long(),
            MDE::long().with_time_hm(),
            YMDE::medium(),
            MDE::medium().with_time_hm(),
            YMDE::medium().with_time_hm(),
            Y::medium(),
            E::long(),
            M::long(),
            M::medium(),
        ];
        Self {
            formatters,
            is_lent: LENT.contains(&locale.id.language.as_str()),
        }
    }

    pub fn write(&self, shape: Shape, at: NaiveDateTime) -> String {
        let own = self.is_lent.then(|| self.compose(shape, at)).flatten();
        own.unwrap_or_else(|| self.format(shape, at))
    }

    /// The lent shapes, put together from those that the language has.
    fn compose(&self, shape: Shape, at: NaiveDateTime) -> Option<String> {
        let part = |shape| self.write(shape, at);
        let (first, between, last) = match shape {
            Shape::ShortDay => {
                let date = part(Shape::ShortDate);
                let day = date.strip_suffix(&part(Shape::Year))?;
                return Some(day.trim_end_matches([',', ' ']).to_owned());
            }
            Shape::Date => (Shape::Day, " ", Shape::Year),
            Shape::DateTime => (Shape::Date, ", ", Shape::Time),
            Shape::WeekdayDay => (Shape::WholeWeekday, ", ", Shape::Day),
            Shape::WeekdayDayTime => (Shape::WeekdayDay, ", ", Shape::Time),
            _ => return None,
        };
        Some([part(first), part(last)].join(between))
    }

    fn format(&self, shape: Shape, at: NaiveDateTime) -> String {
        match converted(at) {
            // Bulgarian adds the word for hours to a time, before a weekday even
            // twice. 14:05 is understood without it.
            Some(moment) => self.formatters[shape as usize]
                .format(&moment)
                .to_string()
                .replace(" ч.", ""),
            // Outside of the years that a calendar knows.
            None => at.to_string(),
        }
    }
}

impl Rules {
    pub fn date(&self, shape: Shape, at: NaiveDateTime) -> String {
        self.dates.write(shape, at)
    }
}

fn converted(at: NaiveDateTime) -> Option<DateTime<Gregorian>> {
    let day = u8::try_from(at.day()).ok()?;
    let month = u8::try_from(at.month()).ok()?;
    let (hour, minute) = (
        u8::try_from(at.hour()).ok()?,
        u8::try_from(at.minute()).ok()?,
    );
    Some(DateTime {
        date: Date::try_new_gregorian(at.year(), month, day).ok()?,
        time: Time::try_new(hour, minute, 0, 0).ok()?,
    })
}

pub fn weekday(day: IcuWeekday) -> Weekday {
    match day {
        IcuWeekday::Monday => Weekday::Mon,
        IcuWeekday::Tuesday => Weekday::Tue,
        IcuWeekday::Wednesday => Weekday::Wed,
        IcuWeekday::Thursday => Weekday::Thu,
        IcuWeekday::Friday => Weekday::Fri,
        IcuWeekday::Saturday => Weekday::Sat,
        IcuWeekday::Sunday => Weekday::Sun,
    }
}
