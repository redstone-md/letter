//! Mail in a language whose words may not judge alone.
//!
//! The lists of most languages are too short to prove that nothing is asked, so
//! such mail stays in sight. It leaves only when the lists found nothing and it
//! is a notice that its sender sends all the time: the same lines, with numbers
//! as they always were, and never one the user had to act on. The second reader
//! may object and never speaks for a mail: one sad sentence in a friendly letter
//! is what it misses most.

use letter_core::{Place, PortError};

use super::{
    Decided,
    context::{Context, fact},
    decide,
};
use crate::{
    domain::figures,
    model::{
        decision::{Act, Target},
        reason::{ReasonValue, Rule},
        text::TextKey,
    },
    ports::{history::History, ledger::Ledger, second_opinion::SecondOpinion},
};

/// From this weight on the reader takes a sentence for news.
const NEWS: f32 = 0.0;
/// Earlier mails with the same text that are asked what became of them.
const MOST_ALIKE: usize = 50;

/// Lets a mail pass that is in Unclear for its language alone.
pub(crate) fn release(
    context: &mut Context,
    decided: Decided,
    ledger: &dyn Ledger,
    reader: &dyn SecondOpinion,
    history: &dyn History,
) -> Result<Decided, PortError> {
    if decided.place != Place::Unclear || !may_leave(context) {
        return Ok(decided);
    }
    let Some(witnesses) = context.habit.routine(context.facts, context.at) else {
        return Ok(decided);
    };
    if !has_usual_figures(context, history)?
        || is_news(context, reader)
        || mattered_before(context, witnesses, ledger, history)?
    {
        return Ok(decided);
    }
    context.is_understood = true;
    let judged = decide(context, ledger);
    context.is_understood = false;
    let mut judged = judged?;
    if judged.place != Place::Ordinary {
        return Ok(decided);
    }
    judged.reasons = vec![fact(Rule::UsualText, ReasonValue::KnownOrganisation)];
    judged.gate = decided.gate;
    Ok(judged)
}

/// In a language that Letter does not know at all, nothing would notice what is
/// wrong with the text.
fn may_leave(context: &Context) -> bool {
    let facts = context.facts;
    !context.is_understood
        && facts.text.nearly.is_some()
        && context.is_sure()
        && !context.is_first_mail
        && !context.has_gap()
}

fn has_usual_figures(context: &Context, history: &dyn History) -> Result<bool, PortError> {
    let found = &context.facts.figures;
    let Some(part) = context.evidence.content.alternatives.first() else {
        return Ok(false);
    };
    // That no figure is unusual means nothing where one was not understood.
    if figures::has_unread(part) {
        return Ok(false);
    }
    if found.is_empty() {
        return Ok(true);
    }
    let earlier = context.earlier_figures(history)?;
    Ok(figures::are_usual(found, &earlier, &part.text))
}

fn is_news(context: &Context, reader: &dyn SecondOpinion) -> bool {
    let look = reader.look(&context.evidence.content, &[]);
    look.is_some_and(|look| look.weight >= NEWS)
}

/// Whether the user ever had to act on a mail with such a text. The sensor in
/// the cellar says the same words the second time.
fn mattered_before(
    context: &Context,
    texts: Vec<TextKey>,
    ledger: &dyn Ledger,
    history: &dyn History,
) -> Result<bool, PortError> {
    let Some(alike) = history.messages_of(&Target::Text(texts), None, MOST_ALIKE)? else {
        return Ok(true);
    };
    for key in alike {
        if key == context.evidence.key {
            continue;
        }
        if ledger.case_of(&key)?.is_some() {
            return Ok(true);
        }
        let said = ledger.decision(&Target::Mail(key))?;
        let is_raised = |act| matches!(act, Act::NeedsMe | Act::AlwaysForward | Act::Later);
        if said.is_some_and(|decision| is_raised(decision.content.act)) {
            return Ok(true);
        }
    }
    Ok(false)
}
