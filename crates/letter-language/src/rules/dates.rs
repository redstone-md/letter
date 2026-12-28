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

/// One formatter for each shape, in their order.
pub struct Dates([Formatter; SHAPES]);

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
        Self(formatters![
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
        ])
    }

    pub fn write(&self, shape: Shape, at: NaiveDateTime) -> String {
        match converted(at) {
            // Bulgarian adds the word for hours to a time, before a weekday even
            // twice. 14:05 is understood without it.
            Some(moment) => self.0[shape as usize]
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
