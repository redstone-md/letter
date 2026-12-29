//! Numbers that are unlike all earlier ones in their place.
//!
//! A backup of 0.1 GB after two hundred of 212 GB, or a payment ten times as
//! large as any before, needs no word that a list could have. Every sender is
//! compared with himself, so this holds in every language.

mod reading;

pub(crate) use reading::figures;

use crate::model::figure::{Figure, FoundFigure};

/// Fewer values show nothing usual.
const ENOUGH: usize = 5;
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

/// The first figure that is far from the values its place had in earlier mail.
pub(crate) fn odd_one<'f>(
    found: &'f [FoundFigure],
    earlier: &[Vec<Figure>],
) -> Option<&'f FoundFigure> {
    found.iter().find(|found| {
        let places = earlier.iter().flatten();
        let alike = places.filter(|figure| figure.place == found.figure.place);
        is_far(
            found.figure.value,
            alike.map(|figure| figure.value).collect(),
        )
    })
}

fn is_far(value: i64, mut values: Vec<i64>) -> bool {
    if values.len() < ENOUGH {
        return false;
    }
    values.sort_unstable();
    let usual = if values.len() < MANY {
        values.as_slice()
    } else {
        &values[1..values.len() - 1]
    };
    let (Some(&least), Some(&most)) = (usual.first(), usual.last()) else {
        return false;
    };
    if least < 0 {
        return false;
    }
    if value < 0 || (value == 0 && least > 0) {
        return true;
    }
    let (jump, from) = if value > most {
        (value - most, most)
    } else {
        (least - value, least)
    };
    if jump <= SMALL {
        return false;
    }
    let is_unlike = value > most.saturating_mul(FAR) || value.saturating_mul(FAR) < least;
    let changes = most - least;
    let is_leap = jump > changes.saturating_mul(STEPS) && jump >= from / PART;
    is_unlike || is_leap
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
        assert!(!is_far(100, usual()[..3].to_vec()), "too few to tell");
        assert!(!is_far(3_000, vec![0, 1_000, 0, 0, 1_000]), "few errors");
        assert!(is_far(-5_000, vec![90_000; 6]));
        assert!(!is_far(-5_000, vec![-9_000, 90_000, 1, 2, 3, 4]));
    }

    #[test]
    fn a_leap_is_measured_by_how_much_the_values_change() {
        let degrees = [22, 23, 26, 24, 25, 22, 23, 24, 25, 26].map(|it| it * 1_000);
        assert!(is_far(44_000, degrees.to_vec()));
        assert!(!is_far(29_000, degrees.to_vec()));
        let nodes = vec![14_000; 10];
        assert!(is_far(9_000, nodes.clone()));
        assert!(!is_far(13_000, nodes));
    }
}
