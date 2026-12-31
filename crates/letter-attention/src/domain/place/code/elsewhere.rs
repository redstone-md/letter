//! What else a number may be that a mail asks to type: the number of an order or
//! a user, an amount, a bus stop. Silence costs less than such a number offered as
//! a code.

use std::ops::Range;

use super::{
    around::Around,
    doubt::{end_of_subject, sentence},
    life,
    sentences::sentences,
    speakers::Speakers,
};
use crate::domain::{
    mask::within,
    wording::{EVERY_LANGUAGE, List, Part, Text, is_word},
};

/// So far from a number stands what it belongs to: "Order 40718835".
const BESIDE: usize = 60;
/// So far from a weekday stand the figures of its date.
const DATE: usize = 25;
/// So much of the next sentence tells that a number is a user's.
const NEXT: usize = 160;
/// So far before a number stands what it was asked for: "You want a new password".
const BEFORE: usize = 240;
/// In so many places a number is looked at, so that a hostile mail costs no time.
const PLACES: usize = 10;

/// What stands directly before a code: "type", "the digits", "code", "is".
const EXPECTED: [List; 10] = [
    List::Typing,
    List::Filler,
    List::Page,
    List::Digits,
    List::Number,
    List::Code,
    List::Whole,
    List::Pin,
    List::Is,
    List::Enter,
];

/// Whether the number at a place is known for something else, by the sentences
/// that ask for it, the subject and the words around.
pub(super) fn is_for_something_else(
    text: &Text<'_>,
    at: &Range<usize>,
    asking: &[Part<'_>],
    near: Part<'_>,
) -> bool {
    let subject = text.part(0..end_of_subject(text.as_str()));
    asking.iter().any(|sentence| {
        let speakers = Speakers::asking(*sentence);
        let names = |lists: &[List], part| {
            let mut lists = lists.iter();
            lists.any(|list| speakers.name_beside_accounts(*list, part))
        };
        speakers.only_tell(*sentence)
            || names(
                &[List::Other, List::Purchase, List::Sent, List::Card],
                *sentence,
            )
            || names(&[List::Other, List::Purchase], subject)
            || [subject, *sentence]
                .into_iter()
                .any(|part| names(&[List::Figure], part))
            || [subject, near]
                .into_iter()
                .any(|part| names(&[List::Place, List::Lasting], part))
            || waits_for_a_day(text, at, speakers, *sentence)
            || is_known(text, at, *sentence)
    })
}

/// So many figures in a row are the number of a customer or a device rather than a
/// code, when no word calls them one and no password is chosen anew.
const LONG: usize = 8;

/// "Enter 40718835 on the login page. Your password arrives in a separate letter":
/// the name of a user. A code that ends in minutes is none.
pub(super) fn is_of_a_user(text: &Text<'_>, at: &Range<usize>) -> bool {
    let whole = text.as_str();
    let next = next_sentence(text, sentence(whole, at).end, NEXT);
    let number = &whole[at.clone()];
    let is_long = number.len() >= LONG && number.bytes().all(|sign| sign.is_ascii_digit());
    let from = whole.floor_char_boundary(at.start.saturating_sub(BEFORE));
    let near = text.part(from..next.end());
    let renews = || {
        let subject = text.part(0..end_of_subject(whole));
        [subject, near]
            .into_iter()
            .any(|part| says(List::Password, part) && says(List::Renew, part))
    };
    ((is_long && !renews()) || (says(List::Password, next) && !says(List::Renew, next)))
        && !life::ends_within_the_hour(text, at.clone())
}

fn says(list: List, part: Part<'_>) -> bool {
    part.words_of(list, EVERY_LANGUAGE).next().is_some()
}

/// The sentence that begins behind a place, up to so many bytes.
fn next_sentence<'t>(text: &'t Text<'_>, end: usize, reach: usize) -> Part<'t> {
    let whole = text.as_str();
    let behind = whole[end..].trim_start_matches(|sign| !is_word(sign));
    let from = whole.len() - behind.len();
    sentences(text.part(from..from + within(behind, reach).len()))[0]
}

/// Whether a user types the number at a place again and again, or finds something
/// by it.
pub(super) fn is_known(text: &Text<'_>, at: &Range<usize>, asking: Part<'_>) -> bool {
    let speakers = Speakers::asking(asking);
    asks_for_a_password(speakers, asking) || is_numbered(text, at, speakers)
}

/// "Type 20417733 on the page and then your password" asks for the name of a user.
/// "Type 7306 to choose a new password" brings a code.
fn asks_for_a_password(speakers: Speakers, sentence: Part<'_>) -> bool {
    speakers.name(List::Password, sentence) && !speakers.name(List::Renew, sentence)
}

/// "Enter R7KM3Z before Sunday", "See you on Monday!": no code to sign in with
/// waits so long. A weekday beside figures only tells when the mail was asked for.
fn waits_for_a_day(
    text: &Text<'_>,
    at: &Range<usize>,
    speakers: Speakers,
    asking: Part<'_>,
) -> bool {
    let whole = text.as_str();
    let is_day = |day: Range<usize>| {
        let from = whole.floor_char_boundary(day.start.saturating_sub(DATE));
        let until = whole.ceil_char_boundary((day.end + DATE).min(whole.len()));
        let from = if at.end <= day.start {
            from.max(at.end)
        } else {
            from
        };
        let until = if day.end <= at.start {
            until.min(at.start)
        } else {
            until
        };
        !whole[from..until].contains(|sign: char| sign.is_ascii_digit())
    };
    [asking, next_sentence(text, asking.end(), BESIDE)]
        .into_iter()
        .any(|part| speakers.words_of(List::Weekday, part).any(is_day))
}

/// "Order 40718835 left our warehouse", "Request 58123904", also where the number
/// stands another time.
fn is_numbered(text: &Text<'_>, at: &Range<usize>, speakers: Speakers) -> bool {
    let whole = text.as_str();
    let number = &whole[at.clone()];
    let places = whole.match_indices(number).filter(|(start, _)| {
        let end = start + number.len();
        !whole[..*start].chars().next_back().is_some_and(is_word)
            && !whole[end..].chars().next().is_some_and(is_word)
    });
    places.take(PLACES).any(|(start, _)| {
        let place = start..start + number.len();
        let sentence = sentence(whole, &place);
        let from = whole.ceil_char_boundary(start.saturating_sub(BESIDE));
        let until = place.end + within(&whole[place.end..], BESIDE).len();
        let beside = text.part(from.max(sentence.start)..until.min(sentence.end));
        let is_named_there = || {
            belongs_to_a_word(text, place.start)
                || [List::Other, List::Purchase]
                    .into_iter()
                    .any(|list| speakers.name_beside_accounts(list, beside))
        };
        has_record(speakers, beside, place.start) || (place != *at && is_named_there())
    })
}

/// Whether a request, a case or a user stands beside a number. "Type 482913 to
/// confirm your request to sign in" asks for a code, while "request to sign in
/// 58123904" gives the number of one.
fn has_record(speakers: Speakers, beside: Part<'_>, number: usize) -> bool {
    let entering: Vec<_> = beside.words_of(List::Account, EVERY_LANGUAGE).collect();
    let mut records = speakers.words_of(List::Record, beside);
    records.any(|record| {
        !entering.iter().any(|it| {
            it.start <= record.start
                && record.end <= it.end
                && it.len() > record.len()
                && (it.end > number
                    || beside
                        .part(it.end..number)
                        .as_str()
                        .contains(char::is_alphabetic))
        })
    })
}

/// "Claim 40718835": a word directly before the number that neither names a code
/// nor asks to type it.
fn belongs_to_a_word(text: &Text<'_>, number: usize) -> bool {
    let before = Around::of(text, &(number..number)).before;
    let words = before.as_str().trim_end_matches(|sign| !is_word(sign));
    let end = before.start() + words.len();
    let is_near = text.as_str()[end..number]
        .chars()
        .all(|sign| " :#.".contains(sign));
    let words = before.part(before.start()..end);
    is_near
        && words.as_str().ends_with(char::is_alphabetic)
        && !EXPECTED.iter().any(|list| {
            let mut words = words.words_of(*list, EVERY_LANGUAGE);
            words.any(|word| word.end == end)
        })
}

/// "123456" and "0000" stand in advice about bad passwords, "424242" in that of
/// programmers, and "5000" or "RT5700X" are amounts and models.
pub(super) fn is_example(number: &str) -> bool {
    let digits: Vec<_> = number.bytes().filter(u8::is_ascii_digit).collect();
    let is_even = |step: u8| digits.windows(2).all(|pair| pair[1] == pair[0] + step);
    let is_repeated = digits.len() >= 6 && digits.iter().zip(&digits[2..]).all(|(a, b)| a == b);
    let is_number = !number.contains(char::is_alphabetic);
    let is_round = digits.len() <= 5 && digits.ends_with(b"00");
    is_round || (is_number && (is_even(0) || is_even(1) || is_repeated))
}
