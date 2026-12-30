//! Amounts of data in words.

use letter_language::Rules;
use rust_i18n::t;

const KILO: f64 = 1024.;

/// `48.2 MB`.
pub fn size(bytes: u64) -> String {
    let bytes = bytes as f64;
    let (number, unit) = if bytes < KILO * KILO {
        (bytes / KILO, "kilobytes")
    } else if bytes < KILO * KILO * KILO {
        (bytes / KILO / KILO, "megabytes")
    } else {
        (bytes / KILO / KILO / KILO, "gigabytes")
    };
    t!(
        format!("dry_run.cost.{unit}"),
        count = Rules::current().decimal(number)
    )
    .into_owned()
}
