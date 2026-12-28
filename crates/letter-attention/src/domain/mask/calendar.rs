//! Words that belong to a date, to a length of time or to an amount of data.

use std::{collections::HashSet, sync::LazyLock};

use crate::domain::demand::{Head, Packs};

/// Months next to a number are part of a date.
pub(super) static MONTHS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    all(
        |head| &head.months,
        "jan january feb february mar march apr april may jun june jul july aug august sep sept \
         september oct october nov november dec december \
         leden ledna únor února březen března duben dubna květen května červen června červenec \
         července srpen srpna září říjen října listopad listopadu prosinec prosince \
         янв январь января фев февраль февраля мар март марта апр апрель апреля май мая июнь июня \
         июль июля авг август августа сен сентябрь сентября окт октябрь октября ноя ноябрь ноября \
         дек декабрь декабря \
         січень січня лютий лютого березень березня квітень квітня травень травня червень червня \
         липень липня серпень серпня вересень вересня жовтень жовтня листопад листопада грудень \
         грудня",
    )
});
pub(super) static WEEKDAYS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    all(
        |head| &head.weekdays,
        "monday tuesday wednesday thursday friday saturday sunday \
         pondělí úterý středa středu čtvrtek pátek sobota sobotu neděle neděli \
         понедельник вторник среда среду четверг пятница пятницу суббота субботу воскресенье \
         понеділок вівторок середа середу четвер п'ятниця п'ятницю п’ятниця п’ятницю субота суботу \
         неділя неділю",
    )
});
/// Too short to be a weekday without a date behind them.
pub(super) static SHORT_WEEKDAYS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words("mon tue wed thu fri sat sun po út st čt pá so ne пн вт ср чт пт сб вс нд")
});
/// They belong to the time or the year before them.
pub(super) static AFTER_TIME: LazyLock<HashSet<&str>> =
    LazyLock::new(|| words("am pm utc gmt cet cest eet eest msk мск bst г р года року"));
/// "1 minute" and "9 minutes" are one wording, and so are "980 MB" and "1.1 GB".
static UNITS: LazyLock<[HashSet<&str>; 6]> = LazyLock::new(|| {
    [
        words(
            "sec second seconds sekunda sekundy sekund сек секунда секунду секунды секунд секунди",
        ),
        words(
            "min minute minutes minuta minutu minuty minut мин минута минуту минуты минут \
             хв хвилина хвилину хвилини хвилин",
        ),
        words(
            "h hr hrs hour hours hodina hodinu hodiny hodin ч час часа часов часы година годину години годин",
        ),
        words("day days den dny dní день дня дней дні днів"),
        words(
            "b kb mb gb tb pb kib mib gib tib pib byte bytes bajt bajty bajtů \
             б кб мб гб тб пб байт байта байти байтів байтов",
        ),
        words("kbps mbps gbps tbps kbit mbit gbit кбит мбит гбит кбіт мбіт гбіт"),
    ]
});

/// One spelling for every form of a unit; `None` for other words.
pub(super) fn unit(word: &str) -> Option<&'static str> {
    let unit = UNITS.iter().position(|forms| forms.contains(word))?;
    ["sec", "min", "hour", "day", "size", "rate"]
        .get(unit)
        .copied()
}

/// Such words change with the number they are grown together with.
pub(super) fn is_of_time_or_size(word: &str) -> bool {
    let dates = [&*MONTHS, &*WEEKDAYS];
    let short = [&*SHORT_WEEKDAYS, &*AFTER_TIME];
    dates.iter().any(|known| known.contains(word))
        || short.iter().any(|known| known.contains(word))
        || unit(word).is_some()
}

/// The words of `list` and those that the languages name.
fn all(of: fn(&Head) -> &Vec<String>, list: &str) -> HashSet<String> {
    let packs = Packs::shared();
    let named = packs.heads().flat_map(|(_, head)| of(head));
    let own = list.split_whitespace().map(str::to_owned);
    own.chain(named.map(|word| word.to_lowercase())).collect()
}

fn words(list: &'static str) -> HashSet<&'static str> {
    list.split_whitespace().collect()
}
