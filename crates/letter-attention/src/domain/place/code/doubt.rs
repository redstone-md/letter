//! What speaks against a number that a mail names as a code. A wrong code is
//! worse than none.

use std::{cell::LazyCell, ops::Range, sync::LazyLock};

use super::{
    AUTHORISES, around,
    beside::ENTER,
    life,
    names::{is_of_a_sender, names_of_accounts},
    sentences,
    speakers::Speakers,
    typed::ACCOUNT,
};
use crate::domain::{
    expression::Expression,
    mask::within,
    wording::{EVERY_LANGUAGE, List, Part, Text},
};

/// So far before a code the thing may be named that it belongs to: "It waits in
/// locker 12 until Friday. Code: 482913". The subject counts as well.
const BEFORE: usize = 300;
/// "Your code: 482913. Show it at the till."
const BEHIND: usize = 160;

/// So far behind a code it may be told what the code belongs to. In a mail about an
/// account a paragraph of its own is a greeting or an advertisement, "Free delivery
/// this week", unless it speaks of codes, an event, a locker or a till, of a
/// discount to be had with the code, "Show it and save ten euros", or of a stay
/// below a code that has a name: "We look forward to welcoming you to our hotel".
pub(super) fn end_of_doubt(text: &Text<'_>, at: &Range<usize>) -> usize {
    let whole = text.as_str();
    let until = at.end + within(&whole[at.end..], BEHIND).len();
    let Some(end) = whole[at.end..until].find("\n\n") else {
        return until;
    };
    let (own, next) = (at.end + end, text.part(at.end + end..until));
    let (line, neighbours) = around::with_neighbours(text, at);
    let subject = text.part(0..end_of_subject(whole));
    let is_for_an_account = || {
        let mut parts = neighbours.iter().chain([&subject, &line]);
        parts.any(|it| ACCOUNT.is_match(*it))
    };
    let is_named = || {
        let mut parts = neighbours.iter().chain([&line]);
        parts.any(|it| !Speakers::of(*it).are_silent())
    };
    let names = |list| next.words_of(list, EVERY_LANGUAGE).next().is_some();
    let is_telling = !Speakers::of(next).are_silent()
        || [List::Event, List::Pickup, List::Till]
            .into_iter()
            .any(names)
        || (names(List::Discount) && names(List::Redeem))
        || (names(List::Lasting) && is_named());
    if is_telling || !is_for_an_account() {
        until
    } else {
        own
    }
}

/// The number of a hotline: "800-482", "0800 7301".
static HOTLINE: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"^(?:800[ -]|0[89]00[ -])").expect("constant pattern"));

pub(super) fn speaks_against(text: &Text<'_>, at: &Range<usize>) -> bool {
    let whole = text.as_str();
    if HOTLINE.is_match(&whole[at.clone()]) || is_quoted(whole, at) {
        return true;
    }
    let from = whole.floor_char_boundary(at.start.saturating_sub(BEFORE));
    let until = end_of_doubt(text, at);
    let speakers = Speakers::of(text.part(from..until));
    if speakers.are_silent() {
        return false;
    }
    let subject = text.part(0..end_of_subject(whole));
    let (before, behind) = (text.part(from..at.start), text.part(at.end..until));
    let sentence = text.part(sentence(whole, at));
    let (line, neighbours) = around::with_neighbours(text, at);
    // Nobody books a room or opens a licence with a code that ends in minutes.
    let is_brief = LazyCell::new(|| life::ends_within_the_hour(text, at.clone()));
    let names = LazyCell::new(|| names_of_accounts(text));
    let lasts = |part| speakers.name_something_lasting(part, &names) || speakers.name_a_place(part);
    let near = || neighbours.iter().chain([&sentence]);
    // "Your verification code is 482913. Enter it to sign in to your class."
    let is_only_a_class = || {
        let mut named = neighbours.iter().chain([&line]);
        named.any(|it| AUTHORISES.is_match(*it)) && speakers.name_only_events(behind)
    };
    let is_to_sign_in = LazyCell::new(|| {
        *is_brief && near().any(|it| AUTHORISES.is_match(*it) || ENTER.is_match(*it))
    });
    let is_event = |part: &Part<'_>| {
        Speakers::events(*part).any(|word| {
            !names.contains(&part.part(word.clone()).as_str())
                && !(*is_to_sign_in && is_of_a_sender(*part, &word))
        })
    };
    speakers.only_tell(sentence)
        || near().any(is_event)
        || speakers.name_another_kind(line)
        || neighbours.iter().any(|it| speakers.name_another_kind(*it))
        || (speakers.name_access(line) && !(*is_brief || ENTER.is_match(text.all())))
        || (([subject, before].into_iter().any(lasts) || (lasts(behind) && !is_only_a_class()))
            && !*is_brief)
}

pub(super) fn end_of_subject(text: &str) -> usize {
    text.find('\n').unwrap_or(text.len())
}

/// The sentence around a place. The subject is one of its own.
pub(super) fn sentence(text: &str, at: &Range<usize>) -> Range<usize> {
    let subject = end_of_subject(text);
    let nearest = if at.start > subject { subject + 1 } else { 0 };
    let from = text
        .ceil_char_boundary(at.start.saturating_sub(BEFORE))
        .max(nearest);
    let until = from + within(&text[from..], at.end - from + BEHIND).len();
    let until = if at.start < subject {
        until.min(subject)
    } else {
        until
    };
    let mut found = from..until.max(at.end);
    for end in sentences::ends(&text[found.clone()]) {
        let end = from + end.start..from + end.end;
        if end.end <= at.start {
            found.start = end.end;
        } else if end.start >= at.end {
            found.end = end.start;
            break;
        }
    }
    found
}

/// "Fraudsters write 'Your code is 482913' and then call": the words that name
/// the code stand in a quotation with it. Quotation marks around the number
/// alone are only an ornament.
fn is_quoted(text: &str, at: &Range<usize>) -> bool {
    let is_mark = |sign: char| "\"„“”«»".contains(sign);
    let from = text.floor_char_boundary(at.start.saturating_sub(BEFORE));
    let before = text[from..at.start]
        .rsplit("\n\n")
        .next()
        .unwrap_or_default();
    let behind = within(&text[at.end..], BEHIND);
    let behind = behind.split("\n\n").next().unwrap_or_default();
    let Some((_, inside)) = before.rsplit_once(is_mark) else {
        return false;
    };
    before.matches(is_mark).count() % 2 == 1
        && inside.contains(char::is_alphabetic)
        && behind.contains(is_mark)
}

pub(super) fn prepare() {
    LazyLock::force(&HOTLINE);
}
