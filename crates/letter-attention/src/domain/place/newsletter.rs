//! Mail that goes to many and is only there to be read.

use std::collections::HashSet;

use letter_core::TextPart;

use super::{context::Context, reader::speaks_to};
use crate::{
    domain::{
        habit::{Habit, Manner},
        structure::names_address,
    },
    model::{
        deadline::DeadlineBasis,
        evidence::Evidence,
        facts::{Facts, MailKind},
        finding::{Finding, Loss, What},
        text::TextPrint,
    },
};

/// One equal sentence is "Unsubscribe"; two are the frame of a newsletter.
const SHARED: usize = 2;

/// How two issues of a newsletter share their frame, the stricter way last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Pattern {
    /// Short sentences count without the ones before them. Too wide for quiet.
    SameWords,
    /// As the quiet gate compares them.
    SameSentences,
}

pub(crate) fn is_one(context: &Context) -> bool {
    // Services put the marks of a newsletter on the reports of their machines.
    let is_report = context.losses().any(|(loss, _)| loss == Loss::Fault);
    !is_report
        && !is_news(context.facts, context.manner)
        && goes_to_many(context.evidence, context.facts)
}

/// Whoever repeats himself has no issues, so what he never wrote is news. Offers
/// and voices of a network are new each time.
pub(crate) fn is_news(facts: &Facts, manner: Manner) -> bool {
    facts.kind == MailKind::Newsletter && manner == Manner::Surprising
}

/// The same in a language whose words may not judge alone. Without the second
/// reader nobody can tell such news from the next issue.
pub(super) fn is_unread_news(context: &Context) -> bool {
    !context.is_understood
        && context.losses().next().is_none()
        && goes_to_many(context.evidence, context.facts)
}

/// It bears the marks of a newsletter and speaks like one.
pub(super) fn goes_to_many(evidence: &Evidence, facts: &Facts) -> bool {
    is_marked(evidence)
        && matches!(
            facts.kind,
            MailKind::Newsletter | MailKind::Advert | MailKind::Social
        )
}

/// `Precedence: bulk` stands on tickets of help desks as well.
pub(super) fn is_marked(evidence: &Evidence) -> bool {
    let bulk = &evidence.content.bulk;
    bulk.list_id.is_some() || bulk.unsubscribe.is_some()
}

/// Whether nobody has to look at it. The marks of a newsletter prove nothing:
/// registrars, banks and landlords send their notices with them. So its words
/// must be understood and ask for nothing, or it must look like the earlier
/// ones, which always invite to something.
pub(super) fn needs_no_look(context: &Context) -> bool {
    (is_one(context) && context.is_understood && context.repeats_itself())
        || is_plain(context, Pattern::SameWords)
}

/// The same without the habit of the sender. That may keep a mail in the list
/// of all mail, and never makes it quiet.
pub(crate) fn asks_for_nothing(context: &Context) -> bool {
    is_plain(context, Pattern::SameSentences)
}

/// `least` is what counts as the frame of earlier issues.
fn is_plain(context: &Context, least: Pattern) -> bool {
    if !is_one(context) || !context.is_understood {
        return false;
    }
    let has = |is_one: fn(&What) -> bool| context.counted().any(|found| is_one(&found.what));
    let has_date = context.deadlines().next().is_some();
    if has_date || has(|what| *what == What::Demand) {
        return false;
    }
    let is_provider = context
        .organisation
        .as_ref()
        .is_some_and(|organisation| organisation.sends_infrastructure);
    // The frame of a newsletter says nothing about a part nobody has seen.
    let is_like_earlier =
        context.known_pattern >= Some(least) && !is_news(context.facts, context.manner);
    if has(|what| *what == What::Notable) && (is_provider || !is_like_earlier) {
        return false;
    }
    is_like_earlier || !has(|what| matches!(what, What::Question | What::Request))
}

/// "The certificate of api.example.com expires on 3 January." Registrars and
/// monitors send this with the marks of a newsletter. An offer expires as well,
/// so the sentence must name the thing by its address.
pub(crate) fn ends_something(context: &Context) -> bool {
    context.losses().any(|(loss, _)| loss == Loss::Expires)
        && context.deadlines().any(|(deadline, _)| {
            deadline.basis == DeadlineBasis::Ends && names_address(&deadline.quote.text)
        })
}

/// "A court stopped the new car park" and "Final reminder: your lesson is
/// waiting" name nothing of the user, so they open no case. Such mail stays in
/// sight. Every other loss in it counts, and so does a court that writes to
/// whoever reads it. Where a language is known only in part, nobody can tell.
pub(crate) fn is_told_to_all(context: &Context) -> bool {
    // The heading above the text often says the subject once more.
    let subject = &context.evidence.content.subject;
    let is_title = |finding: &Finding| {
        let words = context.sentence(finding).map(str::trim);
        finding.source.part == TextPart::Subject
            || words.is_some_and(|words| !words.is_empty() && subject.contains(words))
    };
    let is_general = |loss, finding: &Finding| match loss {
        Loss::Legal => !context.sentence(finding).is_some_and(speaks_to),
        Loss::Overdue => is_title(finding),
        _ => false,
    };
    context.is_understood
        && goes_to_many(context.evidence, context.facts)
        && context.deadlines().next().is_none()
        && context
            .losses()
            .all(|(loss, finding)| is_general(loss, finding))
}

/// Whether mail to many speaks of a loss. An offer always ends soon.
pub(super) fn warns(context: &Context) -> bool {
    let is_offer = matches!(context.facts.kind, MailKind::Advert | MailKind::Social);
    !is_offer && context.losses().any(|(loss, _)| loss != Loss::Expires)
}

/// The first words for which a newsletter is not simply ordinary.
pub(super) fn notable<'a>(context: &Context<'a>) -> Option<&'a Finding> {
    context
        .counted()
        .find(|found| matches!(found.what, What::Notable | What::Withdrawn))
}

/// The best match with the frame of an earlier mail of the sender.
pub(super) fn known_pattern(evidence: &Evidence, facts: &Facts, habit: &Habit) -> Option<Pattern> {
    if !is_marked(evidence) {
        return None;
    }
    let known = habit.texts.iter().map(|text| &text.print);
    let pairs = known.flat_map(|known| facts.prints.iter().map(move |print| (print, known)));
    pairs
        .filter_map(|(print, known)| shared_frame(print, known))
        .max()
}

fn shared_frame(print: &TextPrint, known: &TextPrint) -> Option<Pattern> {
    let sentences: HashSet<_> = known.sentences.iter().collect();
    let shared = print.sentences.iter().filter(|it| sentences.contains(it));
    if shared.count() >= SHARED {
        return Some(Pattern::SameSentences);
    }
    let shared = print.wording().intersection(&known.wording()).count();
    (shared >= SHARED).then_some(Pattern::SameWords)
}
