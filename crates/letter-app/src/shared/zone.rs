//! The time zone of this computer, by its name.
//!
//! Dates are shown with `chrono::Local`, but the rules and the reminders need a
//! zone with a name. Both must follow the same source, or "until 18:00" is read
//! for one city and shown for another.

use chrono::{DateTime, Local, Offset, Utc};
use chrono_tz::Tz;
use letter_language::{Rules, Shape};

/// Where the files of the zones lie; `TZ` may name one of them.
#[cfg(unix)]
const FILES: &str = "zoneinfo/";

/// The zone that `chrono::Local` uses as well.
pub fn local_zone() -> Tz {
    #[cfg(unix)]
    if let Some(zone) = std::env::var("TZ").ok().and_then(|name| named(&name)) {
        return zone;
    }
    let system = iana_time_zone::get_timezone().ok();
    let system = system.and_then(|name| name.parse::<Tz>().ok());
    let shown = Local::now().offset().fix().local_minus_utc();
    let is_shown = |zone: &Tz| {
        let now = Utc::now().with_timezone(zone);
        now.offset().fix().local_minus_utc() == shown
    };
    system
        .filter(is_shown)
        .or_else(|| fixed(shown))
        .unwrap_or(Tz::UTC)
}

/// `18:00 Asia/Tokyo`, for a moment that somebody wrote down where clocks show
/// another time than here. The day stands with it when that is another one too.
pub fn elsewhere(at: DateTime<Utc>, zone: Tz) -> Option<String> {
    let (there, here) = (at.with_timezone(&zone), at.with_timezone(&Local));
    let (there, here) = (there.naive_local(), here.naive_local());
    let shape = if there.date() == here.date() {
        Shape::Time
    } else {
        Shape::ShortWeekdayDayTime
    };
    let time = || Rules::current().date(shape, there);
    (there != here).then(|| format!("{} {}", time(), zone.name()))
}

/// "Europe/Prague", ":Europe/Prague" or the file of a zone. A rule such as
/// "CET-1CEST" names none.
#[cfg(unix)]
fn named(name: &str) -> Option<Tz> {
    let name = name.trim_start_matches(':');
    let name = name.rsplit_once(FILES).map_or(name, |(_, name)| name);
    name.parse().ok()
}

/// A zone that is so many seconds before UTC all year. Their names count the
/// other way round.
fn fixed(seconds: i32) -> Option<Tz> {
    let hours = -(seconds / 3600);
    format!("Etc/GMT{hours:+}").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_zone_is_read_in_each_way_it_may_be_written() {
        for name in [
            "Europe/Prague",
            ":Europe/Prague",
            "/usr/share/zoneinfo/Europe/Prague",
        ] {
            assert_eq!(named(name), Some(Tz::Europe__Prague), "{name}");
        }
        assert_eq!(named("XYZ-1ABC"), None);
    }

    #[test]
    fn the_rules_and_the_screen_agree_on_the_hour() {
        let now = Utc::now();
        let read = now.with_timezone(&local_zone()).naive_local();
        assert_eq!(read, now.with_timezone(&Local).naive_local());
        assert_eq!(elsewhere(now, local_zone()), None);
        let kyiv = now.with_timezone(&fixed(7200).expect("two hours ahead"));
        assert_eq!(kyiv.offset().fix().local_minus_utc(), 7200);
    }
}
