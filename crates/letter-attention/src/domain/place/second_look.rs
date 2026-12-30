//! What the second reader may do: ask the user to look, and nothing else.

use std::collections::HashMap;

use letter_core::{Place, PortError};

use super::{Decided, alert, context::Context, grouping, reader};
use crate::{
    domain::{habit::Manner, mask::Masker, texts::wordings},
    model::{
        decision::{Act, Target},
        facts::MailKind,
        finding::What,
        look::Look,
        parties::Party,
        placement::UnclearGroup,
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
const REPEATED: f32 = 2.0;
/// People write in many ways, and nothing but their words can tell.
const OF_PEOPLE: f32 = 0.3;
/// Taken off when only a part of a newsletter is new.
const PART_IS_NEW: f32 = 0.5;
/// The whole bar for what a newsletter newly says to its reader: few sentences
/// are left there, and the garden plot does not sound like trouble. A guess that
/// weak stands on the line of the newsletters.
const TOLD_TO_READER: f32 = -2.0;
/// In a language whose words may not judge alone all mail stands in Unclear. The
/// reader has to be so much surer before one of them gets a row of its own; the
/// others share the line of what it doubts.
const OWN_ROW: f32 = 1.0;
/// So many earlier mails with a sentence make it one of these.
const OFTEN: u32 = 2;
/// So many with its subject make a mail without anything new routine.
const ROUTINE: u32 = 5;
/// From this weight on the mail of a person the user knows does not wait for
/// the digest.
const WORTH_TELLING: f32 = 2.0;
/// Earlier texts of a person that are compared.
const MOST_TEXTS: usize = 100;

/// Brings ordinary mail to Unclear when a sentence in it looks important, and
/// marks such a row if it stands there already, so that it comes first.
///
/// It never touches Needs me, Quiet, Spam, a case or a decision of the user.
/// Such a row waits for the next digest, unless the reader is very sure about
/// the mail of a person the user has written to: `AlertLimit` lets few of those
/// through.
pub(crate) fn second_look(
    context: &Context,
    decided: &mut Decided,
    opinion: &dyn SecondOpinion,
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
    let sentences = Sentences::of(context, history)?;
    let told = look_at_reader(context, opinion, &sentences);
    let told = told.filter(|look| look.weight >= TOLD_TO_READER);
    // The user let such issues pass, and what they tell of others with them.
    let is_settled = decided.place == Place::Ordinary && context.decisions.is_usual;
    let seen = (!is_settled).then(|| look(context, opinion, &sentences));
    let seen = seen.flatten().filter(|look| look.weight >= bar(context));
    let is_news = seen.is_some();
    let Some(look) = seen.or(told) else {
        return Ok(());
    };
    let seems = context.pointed_out(Rule::SecondOpinion, look.source);
    let is_quiet = decided.alert.as_ref().is_none_or(alert::is_quiet);
    let is_told = is_quiet && is_worth_telling(context, look);
    if is_told {
        decided.alert = Some(alert::for_guess(context));
    }
    if decided.place == Place::Unclear {
        let is_sure = look.weight >= bar(context) + OWN_ROW;
        if context.is_understood || is_news || is_told {
            decided.reasons.push(seems);
        }
        if (context.is_understood && is_news) || is_sure || is_told {
            decided.group = grouping::apart(context, decided.group.take());
        } else if is_news && decided.group == Some(UnclearGroup::Unnoticed) {
            // "Nothing stood out" would not be true.
            decided.group = Some(UnclearGroup::Doubted);
        }
        return Ok(());
    }
    decided.place = Place::Unclear;
    decided.group = if is_news {
        grouping::same_text(context)
    } else {
        Some(UnclearGroup::BulkMail)
    };
    decided
        .alert
        .get_or_insert_with(|| alert::for_digest(context));
    decided.reasons = vec![seems];
    Ok(())
}

fn is_worth_telling(context: &Context, look: Look) -> bool {
    look.weight >= WORTH_TELLING
        && context.is_known_person()
        && context.is_proven()
        && !context.facts.is_bulk
}

/// What is new in the mail counts fully, the rest a little less.
fn look(context: &Context, reader: &dyn SecondOpinion, sentences: &Sentences) -> Option<Look> {
    let content = &context.evidence.content;
    let whole = reader.look(content, &[])?;
    if sentences.known.is_empty() {
        return Some(whole);
    }
    // Nothing is left that he has not written many times, not even the subject,
    // and nothing in it runs out.
    let runs_out = |what: &What| matches!(what, What::Notable | What::Deadline(_) | What::Loss(_));
    if sentences.new.is_empty()
        && sentences.is_subject_known
        && !context.counted().any(|finding| runs_out(&finding.what))
    {
        return None;
    }
    let whole = Look {
        weight: whole.weight - REPEATED,
        ..whole
    };
    let new = reader.look(content, &sentences.known);
    Some(
        new.filter(|new| new.weight >= whole.weight)
            .unwrap_or(whole),
    )
}

/// "Your garden plot goes to another family", between the fox and the baker:
/// what a newsletter never said before and says to whoever reads it. An offer
/// speaks to the reader in every line, and there it means nothing.
fn look_at_reader(
    context: &Context,
    reader: &dyn SecondOpinion,
    sentences: &Sentences,
) -> Option<Look> {
    if !is_known_newsletter(context) {
        return None;
    }
    let (told, others): (Vec<_>, _) = sentences.new.iter().partition(|it| reader::speaks_to(it));
    if told.is_empty() {
        return None;
    }
    let ignored: Vec<_> = sentences.known.iter().chain(others).cloned().collect();
    reader.look(&context.evidence.content, &ignored)
}

/// The sentences of a mail in the words of its sender.
#[derive(Default)]
struct Sentences {
    /// They stood in earlier confirmed mail, but for names and values.
    known: Vec<String>,
    new: Vec<String>,
    is_subject_known: bool,
}

impl Sentences {
    fn of(context: &Context, history: &dyn History) -> Result<Self, PortError> {
        let facts = context.facts;
        // People have no habit, but they have a signature.
        let of_person = match &facts.sender.party {
            Party::Person(_) => history.texts_of(&facts.sender.party, context.at, MOST_TEXTS)?,
            Party::Organisation(_) => Vec::new(),
        };
        let mut mails: HashMap<u64, u32> = HashMap::new();
        let subject = facts.prints.first().map(|print| &print.subject_mask);
        let mut subjects = 0;
        for text in context.habit.texts.iter().chain(&of_person) {
            if Some(&text.print.subject_mask) == subject {
                subjects += text.count;
            }
            for sentence in text.print.wording() {
                *mails.entry(sentence).or_default() += text.count;
            }
        }
        let is_known = |hash: &u64| mails.get(hash).is_some_and(|count| *count >= OFTEN);
        // Only the words are wanted; the hashes come from the print.
        let masker = Masker::new([]);
        let parts = context.evidence.content.alternatives.iter();
        let mut found = Self {
            is_subject_known: subjects >= ROUTINE,
            ..Self::default()
        };
        for (part, print) in parts.zip(&facts.prints) {
            let alone: HashMap<_, _> = print.alone.iter().copied().collect();
            for (hash, sentence) in wordings(part, print, &masker).unwrap_or_default() {
                if is_known(alone.get(&hash).unwrap_or(&hash)) {
                    found.known.push(sentence.words);
                } else {
                    found.new.push(sentence.words);
                }
            }
        }
        Ok(found)
    }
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
        && (!context.decisions.is_usual || is_known_newsletter(context))
        && reasons.all(|reason| match reason.rule {
            Rule::Ordinary => !is_settled(&reason.value),
            Rule::Decision => is_about_the_sender(context),
            _ => false,
        })
}

/// "Stay visible" for an address says that its mail is wanted, not that nothing
/// it writes will ever matter. For mail to many it says just that, unless the
/// mail is no offer and says something new.
fn is_about_the_sender(context: &Context) -> bool {
    let decisions = &context.decisions;
    if context.facts.is_bulk {
        let is_offer = matches!(context.facts.kind, MailKind::Advert | MailKind::Social);
        return !is_offer && decisions.mail.is_none() && decisions.is_outgrown();
    }
    decisions.mail.is_none()
        && decisions.text.is_none()
        && decisions.sender.as_ref().is_some_and(|decision| {
            decision.content.act == Act::StayVisible
                && matches!(decision.content.target, Target::Sender(_))
        })
}

/// How sure the reader has to be. Mail that goes to many, and notices of a
/// sender who always writes the same, are seldom news although they speak of
/// trouble. A notice that breaks with the habit of its sender often is.
fn bar(context: &Context) -> f32 {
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
    let says_anew = matches!(
        context.manner,
        Manner::Usual {
            says_anew: true,
            ..
        }
    );
    if says_anew && is_known_newsletter(context) {
        bar -= PART_IS_NEW;
    }
    bar
}

/// Its frame came before, and it sells nothing.
fn is_known_newsletter(context: &Context) -> bool {
    let is_offer = matches!(context.facts.kind, MailKind::Advert | MailKind::Social);
    context.known_pattern.is_some() && !is_offer
}
