//! Words that belong to a date, to a length of time or to an amount of data.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use crate::domain::demand::{Head, Packs};

/// Months next to a number are part of a date.
pub(super) static MONTHS: LazyLock<HashSet<String>> = LazyLock::new(|| all(|head| &head.months));
pub(super) static WEEKDAYS: LazyLock<HashSet<String>> =
    LazyLock::new(|| all(|head| &head.weekdays));
/// Too short to be a weekday without a date behind them.
pub(super) static SHORT_WEEKDAYS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words("mon tue wed thu fri sat sun po út st čt pá so ne пн вт ср чт пт сб вс нд")
});
/// They belong to the time or the year before them.
pub(super) static AFTER_TIME: LazyLock<HashSet<&str>> =
    LazyLock::new(|| words("am pm utc gmt cet cest eet eest msk мск bst г р года року"));
/// "1 minute" and "9 minutes" are one wording, and so are "980 MB" and "1.1 GB".
/// The packs name the units of time; those of data are signs.
static UNITS: LazyLock<HashMap<String, &str>> = LazyLock::new(|| {
    let mut units = HashMap::new();
    for (name, forms) in [
        (
            "size",
            "b kb mb gb tb pb kib mib gib tib pib byte bytes bajt bajty bajtů bajtov \
             б кб мб гб тб пб байт байта байти байтів байтов octet octets",
        ),
        (
            "rate",
            "kbps mbps gbps tbps kbit mbit gbit кбит мбит гбит кбіт мбіт гбіт",
        ),
    ] {
        units.extend(words(forms).into_iter().map(|form| (form.to_owned(), name)));
    }
    for (_, head) in Packs::shared().heads() {
        let named = &head.units;
        for (name, forms) in [
            ("sec", &named.second),
            ("min", &named.minute),
            ("hour", &named.hour),
            ("day", &named.day),
        ] {
            for form in forms {
                units.entry(form.to_lowercase()).or_insert(name);
            }
        }
    }
    units
});

/// One spelling for every form of a unit; `None` for other words.
pub(super) fn unit(word: &str) -> Option<&'static str> {
    UNITS.get(word).copied()
}

/// Reads the lists before the first mail waits for them.
pub(super) fn prepare() {
    LazyLock::force(&MONTHS);
    LazyLock::force(&WEEKDAYS);
    LazyLock::force(&UNITS);
}

/// Such words change with the number they are grown together with.
pub(super) fn is_of_time_or_size(word: &str) -> bool {
    let dates = [&*MONTHS, &*WEEKDAYS];
    let short = [&*SHORT_WEEKDAYS, &*AFTER_TIME];
    dates.iter().any(|known| known.contains(word))
        || short.iter().any(|known| known.contains(word))
        || unit(word).is_some()
}

/// The words that the languages have in one of their lists.
fn all(of: fn(&Head) -> &Vec<String>) -> HashSet<String> {
    let packs = Packs::shared();
    let named = packs.heads().flat_map(|(_, head)| of(head));
    named.map(|word| word.to_lowercase()).collect()
}

fn words(list: &'static str) -> HashSet<&'static str> {
    list.split_whitespace().collect()
}
