//! `List-Unsubscribe` (RFC 2369) and `List-Unsubscribe-Post` (RFC 8058).

use std::borrow::Cow;

use letter_core::{Address, BulkMarks, is_public_provider};
use percent_encoding::percent_decode_str;
use url::{Host, Url};

use crate::domain::registered::registered_of;

/// Senders give two ways; a longer list is not looked through.
const MAX_WAYS: usize = 10;
const MAX_LENGTH: usize = 4096;
const MAX_KEY: usize = 120;
/// How the subject of a letter that leaves a list begins, in the languages
/// that lists use for it.
const LEAVING: [&str; 16] = [
    "unsubscribe",
    "unsub",
    "leave",
    "remove",
    "stop",
    "signoff",
    "optout",
    "opt-out",
    "cancel",
    "abmelden",
    "abmeldung",
    "austragen",
    "desabonner",
    "baja",
    "odhlasit",
    "otpiska",
];

/// The first way of each kind that Letter would take. Nothing is proven by it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnsubscribeOffers {
    /// Takes the one-click request, once a signature vouches for the headers.
    pub one_click: Option<Url>,
    pub letter: Option<UnsubscribeLetter>,
    /// A page for the user.
    pub page: Option<Url>,
}

/// The letter that a `mailto:` address asks for. It leaves in the name of the
/// user, so the header may choose neither what it says nor, unless the sender
/// signed it, a receiver elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsubscribeLetter {
    pub to: Address,
    /// One word for leaving and at most one key of the list.
    pub subject: String,
}

impl UnsubscribeLetter {
    /// The text of every such letter.
    pub const BODY: &str = "unsubscribe";

    /// Whether the letter goes to those who own the domain of `sender`. Then
    /// it needs no signature: a stranger could only write them to themselves.
    pub(crate) fn stays_with(&self, sender: &str) -> bool {
        if self.to.email.eq_ignore_ascii_case(sender) {
            return true;
        }
        // The mailboxes of a public provider belong to many.
        registered_of(sender).is_some_and(|owner| {
            !is_public_provider(&owner) && registered_of(&self.to.email) == Some(owner)
        })
    }
}

impl UnsubscribeOffers {
    pub fn of(marks: &BulkMarks) -> Self {
        let mut offers = Self::default();
        let header = marks.unsubscribe.as_deref().unwrap_or_default();
        if header.len() > MAX_LENGTH {
            return offers;
        }
        for way in ways(header).take(MAX_WAYS) {
            let Ok(url) = Url::parse(&way) else {
                continue;
            };
            match url.scheme() {
                "mailto" => offers.letter = offers.letter.or_else(|| letter(&url)),
                _ if is_page(&url) => {
                    if marks.is_one_click && is_request_target(&url) {
                        offers.one_click.get_or_insert_with(|| url.clone());
                    }
                    offers.page.get_or_insert(url);
                }
                _ => {}
            }
        }
        offers
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What stands in angle brackets. Mail programs fold long addresses, and that
/// leaves spaces in them.
fn ways(header: &str) -> impl Iterator<Item = String> {
    let parts = header.split('<').skip(1);
    let inner = parts.filter_map(|part| part.split_once('>').map(|(way, _)| way));
    inner.map(|way| way.split_whitespace().collect())
}

/// Whether a request may go to this address: HTTPS at its usual port, to a
/// server with a name. Where the name leads is looked at when it is resolved.
pub(crate) fn is_request_target(url: &Url) -> bool {
    url.scheme() == "https" && url.port().is_none() && is_page(url)
}

/// A browser may show it to the user. A name in front of the host only makes it
/// look like another one.
pub(super) fn is_page(url: &Url) -> bool {
    let is_web = matches!(url.scheme(), "https" | "http");
    let has_name = matches!(url.host(), Some(Host::Domain(name)) if name.contains('.'));
    is_web && has_name && url.username().is_empty() && url.password().is_none()
}

/// One letter to one address. Whatever else the address wants, such as copies
/// to others or a text, stays out.
fn letter(url: &Url) -> Option<UnsubscribeLetter> {
    let to = decoded(url.path())?;
    let is_plain = |sign: char| {
        !(sign.is_whitespace() || sign.is_control() || matches!(sign, ',' | ';' | '<' | '>'))
    };
    // Its capitals stay: lists write a key into the name.
    let to = Address {
        name: String::new(),
        email: to.into_owned(),
    };
    if !to.is_complete() || !to.email.chars().all(is_plain) {
        return None;
    }
    // Here `+` is a plus, other than in a form.
    let mut fields = url.query().unwrap_or_default().split('&');
    let subject = fields.find_map(|field| {
        let (name, value) = field.split_once('=')?;
        name.eq_ignore_ascii_case("subject").then_some(value)
    });
    let subject = subject.and_then(decoded).unwrap_or_default();
    Some(UnsubscribeLetter {
        to,
        subject: leaving_words(&subject),
    })
}

/// What of a subject may stand over a letter in the name of the user: the word
/// for leaving, with or without a key, and one key behind it.
fn leaving_words(subject: &str) -> String {
    let words: Vec<&str> = subject.split_whitespace().collect();
    let is_key = |word: &&str| {
        let is_sign = |sign: char| sign.is_ascii_alphanumeric() || "-_=.:+@/#".contains(sign);
        word.len() <= MAX_KEY && word.chars().all(is_sign)
    };
    let leaves = |word: &&str| {
        let word = word.to_ascii_lowercase();
        LEAVING.iter().any(|known| {
            let key = word.strip_prefix(known);
            key.is_some_and(|key| !key.starts_with(|sign: char| sign.is_ascii_alphabetic()))
        })
    };
    let Some(first) = words.first().filter(|word| is_key(word) && leaves(word)) else {
        return UnsubscribeLetter::BODY.to_owned();
    };
    match words[1..] {
        [key] if is_key(&key) => format!("{first} {key}"),
        _ => (*first).to_owned(),
    }
}

fn decoded(text: &str) -> Option<Cow<'_, str>> {
    percent_decode_str(text).decode_utf8().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offers(header: &str, is_one_click: bool) -> UnsubscribeOffers {
        UnsubscribeOffers::of(&BulkMarks {
            unsubscribe: Some(header.into()),
            is_one_click,
            ..BulkMarks::default()
        })
    }

    #[test]
    fn both_ways_are_found_and_folding_does_not_harm() {
        let header = "<mailto:Leave-Ab1%2Bme=example.com@news.example?subject=stop%20k-1&cc=x@y.example\
             &body=I%20approve>,\r\n (or) <https://news.example/\r\n u?k=1>";
        let found = offers(header, true);

        let letter = found.letter.expect("a letter");
        assert_eq!(letter.to.email, "Leave-Ab1+me=example.com@news.example");
        assert_eq!(letter.subject, "stop k-1");
        let page = Url::parse("https://news.example/u?k=1").ok();
        assert_eq!((&found.one_click, &found.page), (&page, &page));
        assert_eq!(offers("<https://news.example/u>", false).one_click, None);
    }

    #[test]
    fn a_header_puts_no_words_into_the_mouth_of_the_user() {
        for (asked, written) in [
            ("APPROVE%20payment%204711", "unsubscribe"),
            ("Stop%20the%20launch%20today", "Stop"),
            ("unsubscribe%0D%0ABcc:%20x@y.example", "unsubscribe"),
            ("leaveMeAlone", "unsubscribe"),
            ("Unsubscribe:a7%2Fb", "Unsubscribe:a7/b"),
            ("%FF", "unsubscribe"),
        ] {
            let found = offers(&format!("<mailto:a@b.example?subject={asked}>"), false);
            let letter = found.letter.expect("a letter");
            assert_eq!(letter.subject, written, "{asked}");
        }
    }

    #[test]
    fn no_request_goes_to_a_strange_address() {
        for way in [
            "http://news.example/u",
            "https://192.168.1.1/u",
            "https://93.184.216.34/u",
            "https://[::1]/u",
            "https://localhost/u",
            "https://news.example:8443/u",
            "https://bank.example@news.example/u",
        ] {
            let found = offers(&format!("<{way}>"), true);
            assert_eq!(found.one_click, None, "{way}");
        }
    }

    #[test]
    fn a_hostile_header_offers_nothing() {
        let many = format!("{}<https://news.example/u>", "<ftp://a.example>".repeat(50));
        let long = format!("<https://news.example/{}>", "u".repeat(9000));
        for header in [
            "",
            "<",
            "<<>>,<",
            "https://news.example/u",
            "<javascript:alert(1)>",
            "<mailto:>",
            "<mailto:a@b.example,c@d.example>",
            "<mailto:a%0D%0ABcc:x@b.example>",
            "<mailto:%FF@b.example>",
            &many,
            &long,
        ] {
            assert!(offers(header, true).is_empty(), "{header:.60}");
        }
    }
}
