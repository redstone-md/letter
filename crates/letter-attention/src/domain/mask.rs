//! Sentences without their numbers, names and dates.
//!
//! Two notices with the same wording must give the same masks, whatever server,
//! date or reference they name. Everything else has to stay different: a mask
//! that is too wide would hide a new sentence behind an approved one.

use std::{collections::HashSet, sync::LazyLock};

use regex::Regex;
use unicode_segmentation::UnicodeSegmentation;

/// Stands for everything that may change from one notice to the next.
const CHANGING: &str = "#";
/// Text and sentences beyond this are not compared; the text then counts as
/// incomplete.
const MAX_BYTES: usize = 512 * 1024;
const MAX_SENTENCES: usize = 4_000;
const MAX_WORD: usize = 1_000;
/// Shorter names are ordinary words too often.
const MIN_NAME: usize = 3;

/// Months next to a number are part of a date.
static MONTHS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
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
static WEEKDAYS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words(
        "monday tuesday wednesday thursday friday saturday sunday \
         pondělí úterý středa středu čtvrtek pátek sobota sobotu neděle neděli \
         понедельник вторник среда среду четверг пятница пятницу суббота субботу воскресенье \
         понеділок вівторок середа середу четвер п'ятниця п'ятницю п’ятниця п’ятницю субота суботу \
         неділя неділю",
    )
});
/// Too short to be a weekday without a date behind them.
static SHORT_WEEKDAYS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    words("mon tue wed thu fri sat sun po út st čt pá so ne пн вт ср чт пт сб вс нд")
});
/// They belong to the time or the year before them.
static AFTER_TIME: LazyLock<HashSet<&str>> =
    LazyLock::new(|| words("am pm utc gmt cet cest eet eest msk мск bst г р года року"));
/// "1 minute" and "9 minutes" are one wording.
static UNITS: LazyLock<[HashSet<&str>; 4]> = LazyLock::new(|| {
    [
        words(
            "sec second seconds sekunda sekundy sekund сек секунда секунду секунды секунд секунди",
        ),
        words(
            "min minute minutes minuta minutu minuty minut мин минута минуту минуты минут \
             хв хвилина хвилину хвилини хвилин",
        ),
        words(
            "hour hours hodina hodinu hodiny hodin час часа часов часы година годину години годин",
        ),
        words("day days den dny dní день дня дней дні днів"),
    ]
});

fn words(list: &'static str) -> HashSet<&'static str> {
    list.split_whitespace().collect()
}

/// Divides a text into links, addresses, hosts, words with numbers and other
/// words. The first branch that fits wins. It has neither groups nor word
/// boundaries: both would cost ten times the time on Cyrillic text.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?i:https?://|www\.)[^\s<>"]*[^\s<>".,;:!?)\]']
        |[\w.+%-]+@[\w-]+(?:\.[\w-]+)+
        |(?:[A-Za-z0-9_-]+\.)+[a-z]{2,}
        |(?:[0-9A-Fa-f]{0,4}:){2,7}[0-9A-Fa-f]{0,4}
        |[\p{L}_-]*\d+(?:[.,:/\x{a0}\x{202f}]\d+)*[\p{L}\p{N}_-]*
        |[\p{L}\p{M}_]+(?:[’'-][\p{L}\p{M}_]+)*
        "#,
    )
    .expect("constant pattern")
});

static NEIGHBOURS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"#(?:[.,]?\s?#)+").expect("constant pattern"));

static PARAGRAPH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n\s*\n").expect("constant pattern"));

pub(crate) struct Masker {
    /// Lowercase words: the user's names and the names of own servers.
    names: HashSet<String>,
}

/// The masked sentences of one text, in order, each once.
#[derive(Default)]
pub(crate) struct Sentences {
    pub masks: Vec<String>,
    /// False when the text was longer than Letter compares.
    pub is_complete: bool,
}

impl Masker {
    pub fn new<'n>(names: impl IntoIterator<Item = &'n str>) -> Self {
        let names = names
            .into_iter()
            .flat_map(|name| name.split(|sign: char| sign.is_whitespace() || sign == ','))
            .filter(|word| word.chars().count() >= MIN_NAME)
            .map(str::to_lowercase)
            .collect();
        Self { names }
    }

    /// One line, such as a subject.
    pub fn line(&self, text: &str) -> String {
        self.mask(&one_line(within(text, MAX_BYTES))).to_lowercase()
    }

    pub fn sentences(&self, text: &str) -> Sentences {
        let read = within(text, MAX_BYTES).replace('\r', "");
        let mut found = Sentences {
            masks: Vec::new(),
            is_complete: text.len() <= MAX_BYTES,
        };
        let mut known = HashSet::new();
        for paragraph in PARAGRAPH.split(&read) {
            // Masked first: "Traffic is down. 192.0.2.1 is ..." must be divided
            // at the same places whatever stands for the number.
            let joined = one_line(paragraph);
            let masked = self.mask(&joined);
            for sentence in masked.split_sentence_bounds() {
                let sentence = sentence.trim().to_lowercase();
                let has_words = sentence
                    .chars()
                    .any(|sign| sign.is_alphanumeric() || sign == '#');
                if !has_words || known.contains(&sentence) {
                    continue;
                }
                if known.len() == MAX_SENTENCES {
                    found.is_complete = false;
                    return found;
                }
                known.insert(sentence.clone());
                found.masks.push(sentence);
            }
        }
        found
    }

    fn mask(&self, text: &str) -> String {
        let mut masked = String::with_capacity(text.len());
        let mut end = 0;
        for (start, token) in tokens(text) {
            masked.push_str(&text[end..start]);
            end = start + token.len();
            if token
                .chars()
                .all(|sign| !sign.is_numeric() && !is_joint(sign))
            {
                self.word(token, &text[end..], &mut masked);
            } else {
                masked.push_str(&replacement(token));
            }
        }
        masked.push_str(&text[end..]);
        // A date with a time and a list of ports are one changing thing.
        NEIGHBOURS.replace_all(&masked, CHANGING).into_owned()
    }

    fn word(&self, word: &str, rest: &str, masked: &mut String) {
        let lower = word.to_lowercase();
        let key = lower.as_str();
        let before = masked.trim_end_matches([' ', '.', ',']);
        let follows_number = masked.len() - before.len() <= 2 && before.ends_with(CHANGING);
        let is_before_number = rest
            .trim_start_matches([' ', '.', ','])
            .starts_with(|sign: char| sign.is_numeric());
        let is_date = (MONTHS.contains(key) && (follows_number || is_before_number))
            || (SHORT_WEEKDAYS.contains(key) && is_before_number)
            || WEEKDAYS.contains(key);
        let is_time = follows_number && AFTER_TIME.contains(key);
        if is_date || is_time || self.names.contains(key) {
            masked.push_str(CHANGING);
            return;
        }
        let unit = UNITS.iter().position(|forms| forms.contains(key));
        match unit.filter(|_| masked.ends_with("# ")) {
            Some(unit) => masked.push_str(["sec", "min", "hour", "day"][unit]),
            None => masked.push_str(word),
        }
    }
}

/// The tokens of one line with their places. The pattern looks far ahead for an
/// "@", so it is run on every word alone and on pieces of absurdly long ones.
/// Otherwise 500 KB without a space would take minutes.
fn tokens(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = line;
    let pieces = std::iter::from_fn(move || {
        let piece = within(rest, MAX_WORD).split_inclusive(' ').next()?;
        let start = line.len() - rest.len();
        rest = &rest[piece.len()..];
        Some((start, piece))
    });
    pieces.flat_map(|(start, piece)| {
        TOKEN
            .find_iter(piece)
            .map(move |token| (start + token.start(), token.as_str()))
    })
}

/// Signs that only links, addresses and hosts have.
fn is_joint(sign: char) -> bool {
    matches!(sign, '.' | ':' | '@' | '/')
}

fn replacement(token: &str) -> String {
    let is_link = ["http", "www."].iter().any(|start| {
        let beginning = token.get(..start.len());
        beginning.is_some_and(|it| it.eq_ignore_ascii_case(start))
    });
    if is_link && token.contains(['/', '.']) {
        return format!("<{}>", link_domain(token));
    }
    if let Some((_, domain)) = token.rsplit_once('@') {
        return format!("@<{}>", registrable(domain));
    }
    let has_digit = token.contains(char::is_numeric);
    if !has_digit && token.contains(':') {
        // "std::vec" is no address.
        return token.to_owned();
    }
    CHANGING.to_owned()
}

/// The registrable domain a link leads to, or its scheme when it leads to no
/// host.
pub(crate) fn link_domain(target: &str) -> String {
    let target = target.trim().to_lowercase();
    let target = target.as_str();
    if let Some(address) = target.strip_prefix("mailto:") {
        let address = address.split('?').next().unwrap_or_default();
        let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
        return format!("mailto:{}", registrable(domain));
    }
    let after_scheme = match target.split_once("://") {
        Some((_, rest)) => rest,
        None if target.starts_with("www.") => target,
        None => {
            let scheme = target.split(':').next().unwrap_or_default();
            return within(scheme, 20).to_owned();
        }
    };
    let host = after_scheme
        .split(['/', '?', '#', '\\'])
        .next()
        .unwrap_or_default();
    // What stands before "@" is a user name, a well-known trick.
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let without_port = host
        .rsplit_once(':')
        .filter(|(_, port)| port.chars().all(|sign| sign.is_ascii_digit()))
        .map_or(host, |(host, _)| host);
    registrable(without_port)
}

/// `mail.host.example` belongs to `host.example`. An address made of numbers
/// stands for itself.
pub(crate) fn registrable(host: &str) -> String {
    let host = host.trim_end_matches('.').to_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') {
        return host;
    }
    psl::domain_str(&host).map_or_else(|| host.clone(), str::to_owned)
}

/// The beginning of a text, cut on a character boundary.
pub(crate) fn within(text: &str, bytes: usize) -> &str {
    if text.len() <= bytes {
        return text;
    }
    let mut end = bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Joins wrapped lines.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
