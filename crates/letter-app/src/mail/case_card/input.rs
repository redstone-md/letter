//! What the user writes into the fields of the card.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use url::Url;

use crate::shared::dates::DateLabel;

/// The date as the user would write it.
pub(super) fn written(date: DateTime<Utc>) -> String {
    DateLabel::new(date).numeric()
}

/// A date with or without a time, as it is written here or in ISO form. A day
/// alone means its end.
pub(super) fn read_date(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    let with_time = ["%d.%m.%Y %H:%M", "%d.%m.%Y, %H:%M", "%Y-%m-%d %H:%M"];
    let days = ["%d.%m.%Y", "%Y-%m-%d"];
    let end_of_day = NaiveTime::from_hms_opt(23, 59, 0)?;
    let exact = with_time
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(text, format).ok());
    let written = exact.or_else(|| {
        let day = |format: &&str| NaiveDate::parse_from_str(text, format).ok();
        Some(days.iter().find_map(day)?.and_time(end_of_day))
    })?;
    let at = written.and_local_timezone(Local).earliest()?;
    Some(at.to_utc())
}

/// A web address, with the scheme that people leave out.
pub(super) fn read_address(text: &str) -> Option<String> {
    let text = text.trim();
    let whole = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let url = Url::parse(&whole).ok()?;
    let is_web = matches!(url.scheme(), "https" | "http");
    let has_host = url.host_str().is_some_and(|host| host.contains('.'));
    (is_web && has_host).then(|| url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_read_as_they_are_shown() {
        let shown = "29.12.2026 06:10";

        let at = read_date(shown).expect("a date");

        assert_eq!(DateLabel::new(at).numeric(), shown);
        assert_eq!(read_date("2026-12-29 06:10"), Some(at));
        assert!(read_date("29.12.2026") > Some(at));
        assert_eq!(read_date("31.02.2026"), None);
    }

    #[test]
    fn only_web_addresses_are_kept_as_a_panel() {
        let panel = read_address(" panel.host.example/tickets ");
        assert_eq!(panel.as_deref(), Some("https://panel.host.example/tickets"));
        assert_eq!(read_address("file:///etc/passwd"), None);
        assert_eq!(read_address("javascript:alert(1)"), None);
    }
}
