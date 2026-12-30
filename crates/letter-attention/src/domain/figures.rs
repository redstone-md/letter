//! Numbers that are unlike all earlier ones in their place.
//!
//! A backup of 0.1 GB after two hundred of 212 GB, or a payment ten times as
//! large as any before, needs no word that a list could have. Every sender is
//! compared with himself, so this holds in every language. The number of an
//! account is no amount: there any other one is unlike the earlier ones.

mod account_words;
mod accounts;
mod forms;
mod known;
mod lines;
mod reading;
mod shown;
mod steady;
mod units;
mod words;

pub(crate) use account_words::prepare;
pub(crate) use reading::{figures, has_unread};
pub(crate) use steady::{are_usual, first_beyond};
pub(crate) use words::words_of;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};

use self::reading::TIMES;
use crate::model::figure::{Figure, FoundFigure};

/// Fewer values show nothing usual.
const ENOUGH: usize = 5;
/// A monthly report has only so many for a long time. They tell what is usual
/// if they are alike, and only the clearest exception is one then.
const FEW: usize = 2;
/// Few values are alike if the greatest is at most so many times the least.
const ALIKE: i64 = 2;
/// So many times above or below a few values is far away.
const VERY_FAR: i64 = 8;
/// "2 errors" and then none is no exception, "340 paid out" and then nothing
/// is one, in thousandths.
const WORTH_MISSING: i64 = 10_000;
/// "0 receipts cancelled" and then 214 is an exception after a single mail, in
/// thousandths. A counter that begins comes to a dozen.
const FROM_NOTHING: i64 = 100_000;
/// So many times above or below everything usual is far away.
const FAR: i64 = 4;
/// From here on the least and the greatest value may be exceptions.
const MANY: usize = 12;
/// A jump of so many times what the values ever changed is far too: 44 degrees
/// after a year between 22 and 26.
const STEPS: i64 = 3;
/// A jump is at least this part of the value it leaves.
const PART: i64 = 4;
/// "3 errors" after "1 error" is within the usual, in thousandths.
const SMALL: i64 = 2_000;
/// So many values prove that a place hardly changes: 36.4 to 36.8 degrees for
/// weeks, but not a backup that only grows. There a jump of `WIDE` times all it
/// ever changed is news, even if it is only `SLIGHT` part of the value.
const LONG: usize = 20;
const WIDE: i64 = 4;
const SLIGHT: i64 = 25;
const ONE: i64 = 1_000;
/// A time is far from the usual one only beyond this many minutes.
const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;

/// The first figure that is far from the values its place had in earlier mail,
/// the newest first, for a mail that came at this moment.
pub(crate) fn odd_one<'f>(
    found: &'f [FoundFigure],
    earlier: &[Vec<Figure>],
    at: DateTime<Utc>,
) -> Option<&'f FoundFigure> {
    found.iter().find(|found| {
        if known::is_account(found.figure.value) {
            return known::is_new(found.figure, earlier);
        }
        let places = earlier.iter().flatten();
        let alike = places.filter(|figure| figure.place == found.figure.place);
        let values: Vec<i64> = alike.map(|figure| figure.value).collect();
        let value = found.figure.value;
        !steady::begins_anew(value, &values, at) && is_far(value, values)
    })
}

/// The short name of a place or an account.
fn digest(text: &str) -> u32 {
    let hash = Sha256::digest(text.as_bytes());
    let four = hash.first_chunk().copied().unwrap_or_default();
    u32::from_le_bytes(four)
}

fn is_far(value: i64, mut values: Vec<i64>) -> bool {
    let only_grows = values.is_sorted() || values.is_sorted_by(|one, next| one >= next);
    values.sort_unstable();
    if value >= TIMES {
        return is_far_time(value, &values);
    }
    if values.len() < ENOUGH {
        return is_far_from_few(value, &values);
    }
    let usual = if values.len() < MANY {
        values.as_slice()
    } else {
        &values[1..values.len() - 1]
    };
    let (Some(&least), Some(&most)) = (usual.first(), usual.last()) else {
        return false;
    };
    let changes = most - least;
    if least < 0 {
        // Below zero "four times as much" says nothing.
        let jump = (value - most).max(least - value);
        let size = least.abs().max(most.abs());
        return jump > SMALL && jump > changes.saturating_mul(STEPS) && jump >= size / PART;
    }
    if value < 0 || (value == 0 && least > 0) {
        return true;
    }
    let (jump, from) = if value > most {
        (value - most, most)
    } else {
        (least - value, least)
    };
    let is_steady = values.len() >= LONG && changes > 0 && !only_grows;
    if is_steady && jump > changes.saturating_mul(WIDE) && jump >= from / SLIGHT {
        return true;
    }
    if jump <= SMALL {
        return false;
    }
    let is_unlike = value > most.saturating_mul(FAR) || value.saturating_mul(FAR) < least;
    let is_leap = jump > changes.saturating_mul(STEPS) && jump >= from / PART;
    is_unlike || is_leap
}

/// A train that always left at 8:52 and now leaves at 5:52. What comes at
/// another time each day has no usual one.
fn is_far_time(value: i64, sorted: &[i64]) -> bool {
    let (Some(&least), Some(&most)) = (sorted.first(), sorted.last()) else {
        return false;
    };
    if sorted.len() < ENOUGH || least < TIMES {
        return false;
    }
    let away = |other: i64| {
        let minutes = (value - other).abs();
        minutes.min(DAY - minutes)
    };
    let jump = away(least).min(away(most));
    let is_between = (least..=most).contains(&value);
    !is_between && jump > HOUR && jump > (most - least).saturating_mul(STEPS)
}

fn is_far_from_few(value: i64, sorted: &[i64]) -> bool {
    let (Some(&least), Some(&most)) = (sorted.first(), sorted.last()) else {
        return false;
    };
    if least == 0 && most <= ONE && value >= FROM_NOTHING {
        return true;
    }
    if sorted.len() < FEW || least < 0 || most > least.saturating_mul(ALIKE) {
        return false;
    }
    let is_lost = least >= WORTH_MISSING && value.saturating_mul(VERY_FAR) < least;
    is_lost || value > most.max(ONE).saturating_mul(VERY_FAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_far_from_everything_usual_is_odd() {
        let usual = || (0..20).map(|day| 212_000 + day * 100).collect::<Vec<i64>>();
        assert!(!is_far(230_000, usual()));
        assert!(is_far(100, usual()));
        assert!(is_far(0, usual()));
        assert!(is_far(900_000, usual()));
        assert!(!is_far(100, usual()[..1].to_vec()), "too few to tell");
        assert!(!is_far(3_000, vec![0, 1_000, 0, 0, 1_000]), "few errors");
        assert!(is_far(-5_000, vec![90_000; 6]));
        assert!(!is_far(-5_000, vec![-9_000, 90_000, 1, 2, 3, 4]));
    }

    #[test]
    fn values_below_zero_and_times_have_a_usual_range_too() {
        let freezer = [-18, -19, -18, -17, -18, -18].map(|it| it * 1_000);
        assert!(is_far(4_000, freezer.to_vec()));
        assert!(!is_far(-20_000, freezer.to_vec()));
        let train = vec![TIMES + 532; 6];
        assert!(is_far(TIMES + 352, train.clone()));
        assert!(!is_far(TIMES + 540, train));
        let midnight = vec![TIMES + 5; 6];
        assert!(!is_far(TIMES + DAY - 10, midnight));
        let any_time = [60, 400, 900, 1_300, 700].map(|it| TIMES + it);
        assert!(!is_far(TIMES + 10, any_time.to_vec()));
    }

    #[test]
    fn a_leap_is_measured_by_how_much_the_values_change() {
        let degrees = [22, 23, 26, 24, 25, 22, 23, 24, 25, 26].map(|it| it * 1_000);
        assert!(is_far(44_000, degrees.to_vec()));
        assert!(!is_far(29_000, degrees.to_vec()));
        let healthy: Vec<i64> = (0..30).map(|day| 36_400 + day % 5 * 100).collect();
        assert!(is_far(39_700, healthy.clone()), "a fever");
        assert!(!is_far(39_700, healthy[..10].to_vec()), "too few to tell");
        assert!(!is_far(37_300, healthy));
        let nodes = vec![14_000; 10];
        assert!(is_far(9_000, nodes.clone()));
        assert!(!is_far(13_000, nodes));
    }
}
