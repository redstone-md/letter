use std::sync::LazyLock;

use letter_core::{
    CalendarMethod, CalendarPart, MessageContent, SectionKind, SourceRange, TextPart,
};

use crate::{
    domain::{
        demand::Packs,
        expression::Expression,
        mask::{one_line, within},
        place::context::Context,
        rules::Hits,
    },
    model::{
        case::{Case, CaseDraft},
        deadline::{AnswerWay, Deadline, DeadlineBasis, Quote},
        finding::What,
        parties::{OwnObject, Party},
        reason::Rule,
        sender::Relation,
    },
};

const MAX_TITLE: usize = 200;
const MAX_OBJECTS: usize = 20;

/// "Re:", "AW:", "Отв:", "[EXTERNAL]" and the like, any number of them.
/// The words come from the packs; every language is known, because the mail
/// program of the other side speaks its own.
static PREFIXES: LazyLock<Expression> = LazyLock::new(|| {
    let packs = Packs::shared();
    let known = packs.heads().flat_map(|(_, head)| &head.prefixes);
    let known: Vec<String> = known.map(|word| regex::escape(word)).collect();
    let known = known.join("|");
    Expression::new(&format!(
        r"(?i)^\s*(?:(?:{known})\s*(?:\[\d+\])?\s*:|\[(?:external|extern|ext)\])\s*"
    ))
    .expect("the words are escaped")
});

/// What a message says about a case, whether it opens one or repeats it.
pub(crate) fn draft(context: &Context, hits: &Hits) -> CaseDraft {
    let facts = context.facts;
    let due = due(context);
    let is_confirmed = context.decisions.confirms_date;
    let failed_recipient = facts
        .failure
        .as_ref()
        .and_then(|(failure, _)| failure.recipient.clone());
    let who = failed_recipient.unwrap_or_else(|| match facts.sender.name.as_str() {
        "" => facts.sender.address.clone(),
        name => name.to_owned(),
    });
    CaseDraft {
        party: facts.sender.party.clone(),
        who,
        title: title(&context.evidence.content),
        account: context.evidence.account().clone(),
        has_countdown: due.is_some() && (context.is_sure() || is_confirmed),
        due,
        consequence: consequence(context),
        answer_way: answer_way(context),
        case_number: super::numbers(facts).into_iter().next(),
        matter: super::matter(context.evidence, facts),
        objects: objects(context),
        reasons: hits.reasons(),
        invitation: hits
            .has(Rule::Invitation)
            .then_some(facts.appointment.as_ref())
            .flatten()
            .map(|part| part.uid.clone())
            .filter(|uid| !uid.is_empty()),
    }
}

/// The subject without what mail programs added. It is never made up; a mail
/// without a subject shows its first words.
pub(crate) fn title(content: &MessageContent) -> String {
    let subject = one_line(&content.subject);
    let mut title = subject.as_str();
    while let Some(prefix) = PREFIXES.find(title) {
        title = &title[prefix.end()..];
    }
    if !title.is_empty() {
        return within(title, MAX_TITLE).to_owned();
    }
    let words = content
        .alternatives
        .iter()
        .flat_map(|part| part.pieces(SectionKind::Newest))
        .map(|(_, text)| one_line(within(text, MAX_TITLE)))
        .find(|text| !text.is_empty());
    words.unwrap_or_default()
}

/// The title of what a reply answers. `None` when the subject is not a reply.
pub(super) fn replied_title(content: &MessageContent) -> Option<String> {
    let subject = one_line(&content.subject);
    let title = title(content);
    (!title.is_empty() && PREFIXES.is_match(&subject) && subject.ends_with(&title)).then_some(title)
}

/// Whether the subject says nothing the case does not say already. Every mail
/// about a ticket carries its name, and with it the words that opened it.
pub(crate) fn repeats_title(context: &Context, case: &Case) -> bool {
    !context.evidence.content.subject.trim().is_empty()
        && case
            .content
            .title
            .contains(&title(&context.evidence.content))
}

/// The earliest date that lies ahead. An invitation has its start.
pub(super) fn due(context: &Context) -> Option<Deadline> {
    let stated = context
        .deadlines()
        .map(|(deadline, _)| deadline)
        // A date nobody could read stands behind every real one.
        .min_by_key(|deadline| (deadline.at.is_none(), deadline.at))
        .cloned();
    stated.or_else(|| {
        let part = context.facts.appointment.as_ref()?;
        let is_invitation = part.method == CalendarMethod::Request;
        is_invitation.then(|| start_of(context, part)).flatten()
    })
}

/// The date stands in the calendar part, so the subject is what can be marked.
fn start_of(context: &Context, part: &CalendarPart) -> Option<Deadline> {
    let starts = part.starts.as_ref()?;
    let subject = &context.evidence.content.subject;
    Some(Deadline {
        at: starts.at,
        other_reading: None,
        basis: DeadlineBasis::On,
        is_uncertain: false,
        quote: Quote {
            text: subject.clone(),
            source: SourceRange {
                part: TextPart::Subject,
                start: 0,
                end: subject.len(),
            },
        },
    })
}

pub(super) fn consequence(context: &Context) -> Option<Quote> {
    let (_, finding) = context.losses().next()?;
    // The card shows it alone and marks the same words in the mail.
    let source = context.phrase(finding.source);
    Some(Quote {
        text: context.quote(source),
        source,
    })
}

/// What the user set for the organisation counts before the words of a mail.
fn answer_way(context: &Context) -> AnswerWay {
    let set = context
        .organisation
        .as_ref()
        .map_or(AnswerWay::Unknown, |organisation| organisation.answer_way);
    if set != AnswerWay::Unknown {
        return set;
    }
    let stated = context.counted().find_map(|finding| match finding.what {
        What::AnswerWay(way) if way != AnswerWay::Unknown => Some(way),
        _ => None,
    });
    let sender = &context.facts.sender;
    let is_person = matches!(sender.party, Party::Person(_))
        || matches!(sender.relation, Relation::KnownPerson { .. });
    stated.unwrap_or(if is_person {
        AnswerWay::Mail
    } else {
        AnswerWay::Unknown
    })
}

pub(super) fn objects(context: &Context) -> Vec<OwnObject> {
    context
        .own_objects()
        .into_iter()
        .take(MAX_OBJECTS)
        .map(|(object, _)| object)
        .collect()
}
