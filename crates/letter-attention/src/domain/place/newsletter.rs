//! Mail that goes to many and is only there to be read.

use std::collections::HashSet;

use letter_core::PortError;

use super::context::Context;
use crate::{
    domain::structure::names_address,
    model::{
        deadline::DeadlineBasis,
        evidence::Evidence,
        facts::{Facts, MailKind},
        finding::{Finding, Loss, What},
        text::TextPrint,
    },
    ports::history::History,
};

/// Earlier texts of the sender that are compared.
const MOST_TEXTS: usize = 50;
/// One equal sentence is "Unsubscribe"; two are the frame of a newsletter.
const SHARED: usize = 2;

pub(crate) fn is_one(context: &Context) -> bool {
    // Services put the marks of a newsletter on the reports of their machines.
    let is_report = context.losses().any(|(loss, _)| loss == Loss::Fault);
    !is_report && goes_to_many(context.evidence, context.facts)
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
pub(crate) fn needs_no_look(context: &Context) -> bool {
    if !is_one(context) || context.facts.text.language.is_none() {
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
    if has(|what| *what == What::Notable) && (is_provider || !context.has_known_pattern) {
        return false;
    }
    context.has_known_pattern || !has(|what| matches!(what, What::Question | What::Request))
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

/// The first words for which a newsletter is not simply ordinary.
pub(super) fn notable<'a>(context: &Context<'a>) -> Option<&'a Finding> {
    context
        .counted()
        .find(|found| matches!(found.what, What::Notable | What::Withdrawn))
}

/// Whether earlier mail of the sender has the same subject line or shares its
/// frame with this one.
pub(super) fn has_known_pattern(
    evidence: &Evidence,
    facts: &Facts,
    history: &dyn History,
) -> Result<bool, PortError> {
    if !is_marked(evidence) {
        return Ok(false);
    }
    let texts = history.texts_of(&facts.sender.party, evidence.seen_from(), MOST_TEXTS)?;
    Ok(facts
        .prints
        .iter()
        .any(|print| texts.iter().any(|known| shares_frame(print, &known.print))))
}

fn shares_frame(print: &TextPrint, known: &TextPrint) -> bool {
    let sentences: HashSet<_> = known.sentences.iter().collect();
    let shared = print.sentences.iter().filter(|it| sentences.contains(it));
    shared.count() >= SHARED
}
