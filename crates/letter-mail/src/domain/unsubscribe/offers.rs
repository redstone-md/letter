//! `List-Unsubscribe` (RFC 2369) and `List-Unsubscribe-Post` (RFC 8058).

use std::borrow::Cow;

use letter_core::{Address, BulkMarks, is_invisible};
use percent_encoding::percent_decode_str;
use url::{Host, Url};

/// Senders give two ways; a longer list is not looked through.
const MAX_WAYS: usize = 10;
const MAX_LENGTH: usize = 4096;
const MAX_SUBJECT: usize = 300;
const MAX_BODY: usize = 2000;
const USUAL_SUBJECT: &str = "unsubscribe";

/// The first way of each kind that Letter would take. Nothing is proven by it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnsubscribeOffers {
    /// Takes the one-click request, once a signature vouches for the headers.
    pub one_click: Option<Url>,
    pub letter: Option<UnsubscribeLetter>,
    /// A page for the user.
    pub page: Option<Url>,
}

/// The letter that a `mailto:` address asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsubscribeLetter {
    pub to: Address,
    pub subject: String,
    pub body: String,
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
                "https" | "http" if is_page(&url) => {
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
fn is_page(url: &Url) -> bool {
    let has_name = matches!(url.host(), Some(Host::Domain(name)) if name.contains('.'));
    has_name && url.username().is_empty() && url.password().is_none()
}

/// One letter to one address. Whatever else the address wants, such as copies
/// to others, stays out: the letter leaves in the name of the user.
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
    let mut letter = UnsubscribeLetter {
        to,
        subject: String::new(),
        body: String::new(),
    };
    // Here `+` is a plus, other than in a form.
    let fields = url.query().unwrap_or_default().split('&');
    for (name, value) in fields.filter_map(|field| field.split_once('=')) {
        let Some(value) = decoded(value) else {
            continue;
        };
        if name.eq_ignore_ascii_case("subject") {
            letter.subject = clean(&value, MAX_SUBJECT, |_| false);
        } else if name.eq_ignore_ascii_case("body") {
            letter.body = clean(&value, MAX_BODY, |sign| sign == '\n');
        }
    }
    if letter.subject.trim().is_empty() {
        letter.subject = USUAL_SUBJECT.into();
    }
    Some(letter)
}

fn decoded(text: &str) -> Option<Cow<'_, str>> {
    percent_decode_str(text).decode_utf8().ok()
}

fn clean(text: &str, longest: usize, is_kept: impl Fn(char) -> bool) -> String {
    let is_seen = |sign: &char| is_kept(*sign) || !(sign.is_control() || is_invisible(*sign));
    text.chars().filter(is_seen).take(longest).collect()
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
        let header = "<mailto:Leave-Ab1%2Bme=example.com@news.example?subject=stop%20it&cc=x@y.example\
             &body=Please%0D%0Athanks+1>,\r\n (or) <https://news.example/\r\n u?k=1>";
        let found = offers(header, true);

        let letter = found.letter.expect("a letter");
        assert_eq!(letter.to.email, "Leave-Ab1+me=example.com@news.example");
        assert_eq!(letter.subject, "stop it");
        assert_eq!(letter.body, "Please\nthanks+1");
        let page = Url::parse("https://news.example/u?k=1").ok();
        assert_eq!((&found.one_click, &found.page), (&page, &page));
        assert_eq!(offers("<https://news.example/u>", false).one_click, None);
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
