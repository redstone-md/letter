//! Facts of the rules as short sentences in the user's language (section 5.8).

use letter_attention::{Act, Reason, ReasonValue, Rule};
use letter_core::{Gap, SectionKind};
use rust_i18n::t;

use crate::{
    session::attention_state::{CameBack, CameBackWhy, CaseRow, UnclearRow},
    shared::{dates::DateLabel, due::span, plural::plural},
};

/// So many facts of a mail fit into a row.
const IN_ROW: usize = 3;

pub fn reason_words(reason: &Reason) -> String {
    match &reason.value {
        ReasonValue::Quote(words) => match reason.rule {
            Rule::OddFigure => t!("reason.odd_figure", words = first_line(words)).into_owned(),
            Rule::NewAddress => t!("reason.new_address", words = first_line(words)).into_owned(),
            Rule::SecondOpinion => {
                t!("reason.looks_important", words = first_line(words)).into_owned()
            }
            _ => quote(words),
        },
        ReasonValue::AnswerTo(at) => {
            t!("reason.answer_to", date = DateLabel::new(*at).day()).into_owned()
        }
        ReasonValue::TimesWritten(times) => plural("reason.times_written", u64::from(*times)),
        ReasonValue::Undecided { times } => t!("reason.undecided", times = times).into_owned(),
        ReasonValue::OpenFor { minutes, usual } => open_words(*minutes, *usual),
        ReasonValue::Flapping { starts } => plural("reason.flapping", u64::from(*starts)),
        ReasonValue::ManyAtOnce { objects } => plural("reason.many_at_once", u64::from(*objects)),
        ReasonValue::NotDelivered(answer) => {
            let answer = first_line(answer);
            t!("reason.not_delivered", reason = answer).into_owned()
        }
        ReasonValue::Names(object) => t!("reason.names", object = object.value).into_owned(),
        ReasonValue::Invitation(Some(at)) => {
            t!("reason.invitation_at", date = DateLabel::new(*at).moment()).into_owned()
        }
        ReasonValue::NotRead(gap) => gap_words(gap),
        ReasonValue::StandsIn(section) => t!(section_key(*section)).into_owned(),
        ReasonValue::YouDecided { act, at, alike } => decided_words(*act, *at, *alike),
        ReasonValue::SpamWords(words) => {
            let words: Vec<_> = words.iter().map(|word| quote(word)).collect();
            t!("reason.spam_words", words = words.join(", ")).into_owned()
        }
        other => t!(plain_key(other)).into_owned(),
    }
}

/// Facts without a value of their own.
fn plain_key(value: &ReasonValue) -> &'static str {
    match value {
        ReasonValue::AwaitedAnswer => "reason.awaited",
        ReasonValue::AutomaticAnswer => "reason.automatic",
        ReasonValue::AsksQuestion => "reason.asks",
        ReasonValue::NeverSentBefore => "reason.new_text",
        ReasonValue::Invitation(_) => "reason.invitation",
        ReasonValue::InvitationCancelled => "reason.cancelled",
        ReasonValue::SenderNotConfirmed => "reason.not_confirmed",
        ReasonValue::SenderContradicted => "reason.contradicted",
        ReasonValue::FirstMail => "reason.first_mail",
        ReasonValue::ForwardedByYou => "reason.forwarded",
        ReasonValue::NoSenderCheck => "reason.no_check",
        ReasonValue::UrgentBulk => "reason.urgent_bulk",
        ReasonValue::FoundInSpam => "reason.in_spam",
        ReasonValue::JoinsCase => "reason.joins",
        ReasonValue::SaysClosed => "reason.says_closed",
        ReasonValue::ChangedText => "reason.changed",
        ReasonValue::Newsletter => "reason.newsletter",
        ReasonValue::KnownOrganisation => "reason.known",
        ReasonValue::AsksNothing => "reason.asks_nothing",
        ReasonValue::OtherLanguage => "reason.other_language",
        _ => "reason.not_analysed",
    }
}

fn section_key(section: SectionKind) -> &'static str {
    match section {
        SectionKind::Newest => "reason.in_text",
        SectionKind::Signature => "reason.in_signature",
        SectionKind::Quoted => "reason.in_quote",
        SectionKind::Forwarded => "reason.in_forwarded",
        SectionKind::Evidence => "reason.in_evidence",
    }
}

fn gap_words(gap: &Gap) -> String {
    let key = match gap {
        Gap::File(name) => return t!("reason.gap_file", name = name).into_owned(),
        Gap::TextMissing => "reason.gap_text",
        Gap::MiddleMissing => "reason.gap_middle",
        Gap::Cut => "reason.gap_cut",
        Gap::Encrypted => "reason.gap_encrypted",
        Gap::BrokenCalendar => "reason.gap_calendar",
        Gap::TooLarge => "reason.gap_large",
        Gap::Unreadable => "reason.gap_unreadable",
    };
    t!(key).into_owned()
}

fn open_words(minutes: u32, usual: Option<u32>) -> String {
    let words = |minutes: u32| span(chrono::TimeDelta::minutes(i64::from(minutes)));
    match usual {
        Some(usual) => t!(
            "reason.open_usual",
            time = words(minutes),
            usual = words(usual)
        ),
        None => t!("reason.open", time = words(minutes)),
    }
    .into_owned()
}

fn decided_words(act: Act, at: chrono::DateTime<chrono::Utc>, alike: u32) -> String {
    let date = DateLabel::new(at).since();
    let key = match act {
        Act::Done => "reason.you.done",
        Act::Later => "reason.you.later",
        Act::NeedsMe => "reason.you.needs_me",
        Act::AlwaysForward => "reason.you.forward",
        Act::StayVisible => "reason.you.visible",
        Act::Quiet => "reason.you.quiet",
        Act::Spam => "reason.you.spam",
        Act::NotSpam => "reason.you.not_spam",
        Act::NotACase => "reason.you.no_case",
        Act::ConfirmDate => "reason.you.date",
        Act::Pin => "reason.you.pin",
    };
    let words = t!(key, date = date).into_owned();
    if alike > 1 {
        format!("{words} · {}", plural("reason.alike", u64::from(alike)))
    } else {
        words
    }
}

pub fn quote(words: &str) -> String {
    t!("reason.quote", words = first_line(words)).into_owned()
}

/// Words of a mail may hold line breaks where a sentence was wrapped.
fn first_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "You asked for it today", "No answer since Tue".
fn came_back_words(back: &CameBack) -> String {
    let since = DateLabel::new(back.put_away_at);
    match back.why {
        CameBackWhy::Date => {
            let date = DateLabel::new(back.at).since();
            t!("reason.back_date", date = date).into_owned()
        }
        CameBackWhy::NoAnswer => t!("reason.back_no_answer", date = since.since()).into_owned(),
        CameBackWhy::Answer => t!("reason.awaited").into_owned(),
    }
}

/// Why a case stands there, the strongest first. What time and the user added
/// comes before what the mail said.
pub fn case_words(case: &CaseRow) -> Vec<String> {
    let back = case.came_back.as_ref();
    let note = back.filter(|back| !back.note.is_empty());
    let said_closed = case
        .is_said_closed
        .then(|| t!("reason.says_closed").into_owned());
    let just_found = case
        .is_just_found
        .then(|| t!("first_look.just_found").into_owned());
    let mut words: Vec<_> = just_found.into_iter().collect();
    words.extend(back.map(came_back_words));
    words.extend(note.map(|back| quote(&back.note)));
    words.extend(said_closed);
    add_all(&mut words, &case.reasons);
    words
}

pub fn unclear_words(row: &UnclearRow) -> Vec<String> {
    let mut words = Vec::new();
    if row.is_deleted_elsewhere {
        words.push(t!("reason.deleted_elsewhere").into_owned());
    }
    add_all(&mut words, &row.reasons);
    if row.reasons.is_empty() {
        words.push(t!("reason.not_analysed").into_owned());
    }
    words
}

fn add_all(words: &mut Vec<String>, reasons: &[Reason]) {
    for sentence in reasons.iter().map(reason_words) {
        if !words.contains(&sentence) {
            words.push(sentence);
        }
    }
}

/// The part of them that a row shows.
pub fn in_row(words: &[String]) -> String {
    let shown = &words[..words.len().min(IN_ROW)];
    shown.join(" · ")
}
