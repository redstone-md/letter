//! What speaks for a place, said once each: quotes that mean the same stand
//! together, and doubts about the sender come first.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use letter_attention::{Reason, ReasonValue, Rule};
use rust_i18n::t;

use super::reasons::{answered_words, case_notes, quote, reason_words};
use crate::{
    session::attention_state::{CaseRow, UnclearRow},
    shared::{dates::DateLabel, ui::IconName},
};

/// Quotes that stand on one line. More would say the same again.
const QUOTES: usize = 2;

/// One line of a list of reasons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub symbol: IconName,
    pub words: String,
}

/// Why a case stands on Now: what time and the user added, then the mail.
pub fn of_case(case: &CaseRow) -> Vec<Statement> {
    let notes = case_notes(case).into_iter().map(|words| Statement {
        symbol: IconName::History,
        words,
    });
    notes.chain(said(&case.reasons)).collect()
}

pub fn of_unclear(row: &UnclearRow) -> Vec<Statement> {
    let answered = row.answered_at.map(|at| Statement {
        symbol: IconName::Reply,
        words: answered_words(at),
    });
    let deleted = row.is_deleted_elsewhere.then(|| Statement {
        symbol: IconName::Trash,
        words: t!("reason.deleted_elsewhere").into_owned(),
    });
    let unsent = row.awaits_sent.then(|| Statement {
        symbol: IconName::UserPlus,
        words: t!("reason.sent_unread").into_owned(),
    });
    let not_yet = (row.reasons.is_empty() && !row.awaits_sent).then(|| Statement {
        symbol: IconName::Hourglass,
        words: t!("reason.not_analysed").into_owned(),
    });
    // What is doubtful comes first, then the time there is, then the rest.
    let is_doubt = |reason: &Reason| reason.rule == Rule::Sender;
    let (doubts, others): (Vec<_>, Vec<_>) = row.reasons.iter().cloned().partition(is_doubt);
    let due = row.due.map(due_words).map(|words| Statement {
        symbol: IconName::Clock,
        words,
    });
    let doubts = unsent.into_iter().chain(said(&doubts));
    let told = answered.into_iter().chain(deleted);
    let lines = told.chain(doubts).chain(due);
    lines.chain(said(&others)).chain(not_yet).collect()
}

/// The date as the mail tells it. Hours that run out would lend a sender whom
/// nobody confirmed a weight he must not have (5.6).
fn due_words(at: DateTime<Utc>) -> String {
    let date = DateLabel::new(at).moment();
    if at > Utc::now() {
        t!("unclear.answer_by", date = date).into_owned()
    } else {
        t!("unclear.was_due", date = date).into_owned()
    }
}

/// The lines about a mail itself.
pub fn said(reasons: &[Reason]) -> Vec<Statement> {
    let mut lines = Vec::new();
    let (doubts, others): (Vec<_>, Vec<_>) = reasons
        .iter()
        .partition(|reason| reason.rule == Rule::Sender);
    for reason in doubts {
        add(&mut lines, reason);
    }
    let quoted = |rule| {
        let same = others.iter().filter(move |reason| reason.rule == rule);
        distinct(same.copied(), "")
    };
    let losses = quoted(Rule::Loss);
    let mut dates = quoted(Rule::DateAndRequest);
    let named = dates.len();
    dates.retain(|date| {
        let date = tokens(date);
        !losses.iter().any(|loss| overlap(&tokens(loss), &date))
    });
    let loss_key = if dates.len() < named {
        "reason.loss_by_date"
    } else {
        "reason.loss"
    };
    let mut told = HashSet::new();
    let mut names = others.iter().filter_map(|reason| match &reason.value {
        ReasonValue::Names(object) => Some(object.value.as_str()),
        _ => None,
    });
    let named = names.by_ref().fold(Vec::new(), |mut known, name| {
        if !known.contains(&name) {
            known.push(name);
        }
        known
    });
    for reason in &others {
        let (key, quotes) = match (reason.rule, &reason.value) {
            (_, ReasonValue::Names(_)) => {
                let words = t!("reason.names", object = named.join(", ")).into_owned();
                add_words(&mut lines, reason, words);
                continue;
            }
            (Rule::Loss, ReasonValue::Quote(_)) => (loss_key, &losses),
            (Rule::DateAndRequest, ReasonValue::Quote(_)) => ("reason.date", &dates),
            _ => {
                add(&mut lines, reason);
                continue;
            }
        };
        if told.insert(reason.rule) && !quotes.is_empty() {
            let quotes: Vec<_> = quotes.iter().take(QUOTES).copied().map(quote).collect();
            lines.push(Statement {
                symbol: symbol(reason),
                words: t!(key, words = quotes.join(", ")).into_owned(),
            });
        }
    }
    lines
}

fn add(lines: &mut Vec<Statement>, reason: &Reason) {
    add_words(lines, reason, reason_words(reason));
}

fn add_words(lines: &mut Vec<Statement>, reason: &Reason, words: String) {
    if !lines.iter().any(|line| line.words == words) {
        lines.push(Statement {
            symbol: symbol(reason),
            words,
        });
    }
}

fn symbol(reason: &Reason) -> IconName {
    match (&reason.value, reason.rule) {
        (ReasonValue::FirstMail, _) => IconName::UserPlus,
        (_, Rule::Sender | Rule::Spam) => IconName::Spam,
        (ReasonValue::Names(_), _) => IconName::Infrastructure,
        (ReasonValue::NotRead(_), _) => IconName::FileText,
        (ReasonValue::AsksQuestion, _) => IconName::Question,
        (_, Rule::Loss) => IconName::Warning,
        (_, Rule::DateAndRequest | Rule::Invitation) => IconName::Calendar,
        (_, Rule::NewText) => IconName::Draft,
        (_, Rule::KnownPerson) => IconName::Users,
        (_, Rule::MyThread | Rule::MyMailFailed) => IconName::Reply,
        (_, Rule::Decision | Rule::YourPins) => IconName::Check,
        _ => IconName::Info,
    }
}

/// What is doubtful about a sender, on every list the same.
pub fn doubt_symbol(reasons: &[Reason]) -> Option<IconName> {
    let has = |value: &ReasonValue| reasons.iter().any(|reason| reason.value == *value);
    if has(&ReasonValue::SenderNotConfirmed) || has(&ReasonValue::SenderContradicted) {
        Some(IconName::Spam)
    } else {
        has(&ReasonValue::FirstMail).then_some(IconName::UserPlus)
    }
}

/// What a row has room for: the consequence, and one fact of another kind.
/// `subject` stands beside them already.
pub fn in_row(notes: Vec<String>, reasons: &[Reason], subject: &str) -> Vec<String> {
    let by_rule = |rule| {
        let quotes = reasons.iter().filter(move |reason| reason.rule == rule);
        distinct(quotes, subject).into_iter().next()
    };
    let words = [Rule::Loss, Rule::DateAndRequest, Rule::NotUnderstood];
    let words = words.into_iter().find_map(by_rule).map(quote);
    let facts = reasons
        .iter()
        .filter(|reason| !matches!(reason.value, ReasonValue::Quote(_)))
        .map(reason_words);
    let mut shown: Vec<String> = Vec::new();
    for fact in notes.into_iter().chain(words).chain(facts) {
        if !shown.contains(&fact) {
            shown.push(fact);
        }
    }
    if shown.is_empty() {
        // Better the words of the subject again than nothing.
        shown.extend(reasons.first().map(reason_words));
    }
    shown.truncate(2);
    shown
}

/// Quotes without those that repeat another one or the subject. Of two that
/// overlap, the longer one says more and takes the place of the other.
fn distinct<'a>(reasons: impl Iterator<Item = &'a Reason>, subject: &str) -> Vec<&'a str> {
    let subject = tokens(subject);
    let mut kept: Vec<(&str, HashSet<String>)> = Vec::new();
    for reason in reasons {
        let ReasonValue::Quote(quote) = &reason.value else {
            continue;
        };
        let words = tokens(quote);
        if words.is_subset(&subject) {
            continue;
        }
        match kept.iter_mut().find(|(_, other)| overlap(other, &words)) {
            Some(other) if other.1.len() < words.len() => *other = (quote, words),
            Some(_) => {}
            None => kept.push((quote, words)),
        }
    }
    kept.into_iter().map(|(quote, _)| quote).collect()
}

/// Whether half of the shorter one stands in the other.
fn overlap(one: &HashSet<String>, other: &HashSet<String>) -> bool {
    let shared = one.intersection(other).count();
    shared * 2 >= one.len().min(other.len())
}

fn tokens(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(rule: Rule, words: &str) -> Reason {
        Reason {
            rule,
            value: ReasonValue::Quote(words.into()),
            source: None,
        }
    }

    #[test]
    fn a_row_leads_with_the_consequence_and_says_nothing_twice() {
        let new = Reason {
            rule: Rule::NewText,
            value: ReasonValue::NeverSentBefore,
            source: None,
        };
        let reasons = [
            says(Rule::Loss, "copyright complaint"),
            says(Rule::Loss, "be locked"),
            says(Rule::Loss, "IP address may be locked"),
            says(Rule::DateAndRequest, "within 24 hours"),
            new,
        ];
        let row = in_row(Vec::new(), &reasons, "Copyright complaint, web-1");
        assert_eq!(row.len(), 2);
        assert!(row[0].contains("IP address may be locked"), "{row:?}");
        assert!(!row[1].contains("24 hours"), "{row:?}");
    }

    #[test]
    fn a_list_begins_with_the_sender_and_joins_what_means_the_same() {
        let reasons = [
            says(Rule::Loss, "account will be closed"),
            says(Rule::DateAndRequest, "in 14 days"),
            says(Rule::Loss, "all data is deleted"),
            Reason {
                rule: Rule::Sender,
                value: ReasonValue::SenderNotConfirmed,
                source: None,
            },
        ];
        let lines = said(&reasons);
        let symbols: Vec<_> = lines.iter().map(|line| line.symbol).collect();
        let expected = [IconName::Spam, IconName::Warning, IconName::Calendar];
        assert_eq!(symbols, expected);
        assert!(lines[1].words.contains("all data is deleted"));
    }
}
