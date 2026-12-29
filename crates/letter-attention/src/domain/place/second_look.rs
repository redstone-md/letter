//! What the second reader may do: ask the user to look, and nothing else.

use std::collections::HashMap;

use letter_core::{Place, PortError};

use super::{Decided, alert, context::Context, group};
use crate::{
    domain::{habit::Manner, mask::Masker, texts::wordings},
    model::{
        decision::{Act, Target},
        facts::MailKind,
        look::Look,
        parties::Party,
        reason::{ReasonValue, Rule},
    },
    ports::{history::History, second_opinion::SecondOpinion},
};

/// Added to the bar, in the measure of `Look::weight`; tuned on invented mail.
const FOR_MANY: f32 = 0.75;
const USUAL: f32 = 2.0;
const SURPRISING: f32 = 0.5;
/// For sentences the sender wrote before. News that comes back is still news,
/// but the notice of a law firm under each of its mails is not.
/// People write in many ways, and nothing but their words can tell.
const OF_PEOPLE: f32 = 0.3;
const REPEATED: f32 = 2.0;
/// So many earlier mails with a sentence make it one of these.
const OFTEN: u32 = 2;
/// Earlier texts of a person that are compared.
const MOST_TEXTS: usize = 100;

/// Brings ordinary mail to Unclear when a sentence in it looks important, and
/// marks such a row if it stands there already, so that it comes first.
///
/// It never touches Needs me, Quiet, Spam, a case or a decision of the user,
/// and such a row waits for the next digest: a guess may not interrupt anybody.
pub(crate) fn second_look(
    context: &Context,
    decided: &mut Decided,
    reader: &dyn SecondOpinion,
    history: &dyn History,
) -> Result<(), PortError> {
    let is_open_to_doubt = match decided.place {
        Place::Unclear => true,
        Place::Ordinary => is_guess(context, decided),
        _ => false,
    };
    if !is_open_to_doubt {
        return Ok(());
    }
    let Some(look) = look(context, reader, history)? else {
        return Ok(());
    };
    if look.weight < bar(context) {
        return Ok(());
    }
    let seems = context.quoted(Rule::SecondOpinion, look.source);
    if decided.place == Place::Unclear {
        decided.reasons.push(seems);
        return Ok(());
    }
    decided.place = Place::Unclear;
    decided.group = group::same_text(context);
    decided
        .alert
        .get_or_insert_with(|| alert::for_digest(context));
    decided.reasons = vec![seems];
    Ok(())
}

/// What is new in the mail counts fully, the rest a little less.
pub(super) fn look(
    context: &Context,
    reader: &dyn SecondOpinion,
    history: &dyn History,
) -> Result<Option<Look>, PortError> {
    let content = &context.evidence.content;
    let Some(whole) = reader.look(content, &[]) else {
        return Ok(None);
    };
    let known = written_before(context, history)?;
    if known.is_empty() {
        return Ok(Some(whole));
    }
    let whole = Look {
        weight: whole.weight - REPEATED,
        ..whole
    };
    let new = reader.look(content, &known);
    Ok(Some(
        new.filter(|new| new.weight >= whole.weight)
            .unwrap_or(whole),
    ))
}

/// The sentences of the mail that stood in earlier confirmed mail of its
/// sender, but for names and values.
fn written_before(context: &Context, history: &dyn History) -> Result<Vec<String>, PortError> {
    let facts = context.facts;
    // People have no habit, but they have a signature.
    let of_person = match &facts.sender.party {
        Party::Person(_) => history.texts_of(&facts.sender.party, context.at, MOST_TEXTS)?,
        Party::Organisation(_) => Vec::new(),
    };
    let mut mails: HashMap<u64, u32> = HashMap::new();
    for text in context.habit.texts.iter().chain(&of_person) {
        for sentence in text.print.wording() {
            *mails.entry(sentence).or_default() += text.count;
        }
    }
    let is_known = |hash: &u64| mails.get(hash).is_some_and(|count| *count >= OFTEN);
    // Only the words are wanted; the hashes come from the print.
    let masker = Masker::new([]);
    let mut known = Vec::new();
    for (part, print) in context
        .evidence
        .content
        .alternatives
        .iter()
        .zip(&facts.prints)
    {
        let alone: HashMap<_, _> = print.alone.iter().copied().collect();
        let sentences = wordings(part, print, &masker).unwrap_or_default();
        let repeated = sentences
            .into_iter()
            .filter(|(hash, _)| is_known(alone.get(hash).unwrap_or(hash)));
        known.extend(repeated.map(|(_, sentence)| sentence.words));
    }
    Ok(known)
}

/// Only the rules said that nothing is to be done, neither a case nor the user.
fn is_guess(context: &Context, decided: &Decided) -> bool {
    let is_settled = |value: &ReasonValue| {
        matches!(
            value,
            ReasonValue::InvitationCancelled | ReasonValue::AutomaticAnswer
        )
    };
    let mut reasons = decided.reasons.iter();
    context.case.is_none()
        && !context.decisions.is_usual
        && reasons.all(|reason| match reason.rule {
            Rule::Ordinary => !is_settled(&reason.value),
            Rule::NothingSeen => true,
            Rule::Decision => is_about_the_sender(context),
            _ => false,
        })
}

/// "Stay visible" for an address says that its mail is wanted, not that nothing
/// it writes will ever matter. For mail to many it says just that.
fn is_about_the_sender(context: &Context) -> bool {
    let decisions = &context.decisions;
    !context.facts.is_bulk
        && decisions.mail.is_none()
        && decisions.text.is_none()
        && decisions.sender.as_ref().is_some_and(|decision| {
            decision.content.act == Act::StayVisible
                && matches!(decision.content.target, Target::Sender(_))
        })
}

/// How sure the reader has to be. Mail that goes to many, and notices of a
/// sender who always writes the same, are seldom news although they speak of
/// trouble. A notice that breaks with the habit of its sender often is.
pub(super) fn bar(context: &Context) -> f32 {
    let mut bar = 0.0;
    if context.facts.is_bulk {
        bar += FOR_MANY;
    } else if context.facts.kind == MailKind::Person {
        bar -= OF_PEOPLE;
    }
    match context.manner {
        Manner::Usual {
            says_anew: false, ..
        } => bar += USUAL,
        Manner::Surprising => bar -= SURPRISING,
        _ => {}
    }
    bar
}
