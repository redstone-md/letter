//! Mail that goes to many and is only there to be read.

use std::collections::HashSet;

use letter_core::{AddressPattern, TextPart, is_public_provider};

use super::{context::Context, reader::speaks_to};
use crate::{
    domain::{
        habit::{Habit, Manner},
        role::keeps_accounts,
        structure::{names_address, names_domain, names_one_thing},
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
    // The frame of a newsletter says nothing about a part nobody has seen.
    let is_like_earlier =
        context.known_pattern >= Some(least) && !is_news(context.facts, context.manner);
    if has(|what| *what == What::Notable) && (is_from_provider(context) || !is_like_earlier) {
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
/// whoever reads it, or about something of his. Where a language is known only
/// in part, nobody can tell.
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
            .all(|(loss, finding)| is_general(loss, finding) && !is_about_him(context, finding))
}

/// Whether mail to many speaks of a court or a debt that is the reader's own.
pub(crate) fn sues_the_reader(context: &Context) -> bool {
    context.losses().any(|(loss, finding)| {
        matches!(loss, Loss::Legal | Loss::Overdue) && is_about_him(context, finding)
    })
}

/// "Court order concerning example.com": the domain of his own mailbox, from
/// whomever it comes, or one certain thing in the mail of somebody who keeps
/// an account of his. The user need not have listed what is his.
fn is_about_him(context: &Context, finding: &Finding) -> bool {
    let content = &context.evidence.content;
    let mut thought: Vec<&str> = context.sentence(finding).into_iter().collect();
    if finding.source.part == TextPart::Subject {
        // "Final notice: domain example.com is unpaid" is one thought, and
        // the text goes on with it.
        let text = content.alternatives.first().map(|part| part.text.trim());
        thought = vec![content.subject.as_str()];
        thought.extend(text.and_then(|text| text.lines().next()));
    }
    let receiver = &context.evidence.receiver;
    let mut domains = receiver
        .own_addresses
        .iter()
        .filter_map(|address| match address {
            AddressPattern::Exact(address) => address.rsplit_once('@').map(|(_, domain)| domain),
            AddressPattern::Domain(domain) => Some(domain.as_str()),
        });
    let is_named = |domain| thought.iter().any(|words| names_domain(words, domain));
    domains.any(|domain| !is_public_provider(domain) && is_named(domain))
        || (is_from_provider(context) || keeps_accounts(&context.facts.sender.address))
            && thought.into_iter().any(names_one_thing)
}

fn is_from_provider(context: &Context) -> bool {
    let organisation = context.organisation.as_ref();
    organisation.is_some_and(|organisation| organisation.sends_infrastructure)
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
