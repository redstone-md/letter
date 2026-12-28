//! Why a mail does not stand among the ordinary ones: every rule that spoke
//! and every condition of ordinary mail that it does not meet.
//!
//! The library keeps only the reasons it shows. The conditions of step 6 are
//! therefore read from the facts once more, and `is_explained` tells when both
//! disagree, so that a changed rule cannot go unnoticed here.

use letter_attention::{
    AutomaticAnswer, Facts, Finding, History, Ledger, Loss, MailKind, Party, Place, Reason,
    ReasonValue, Relation, Rule, Standing, What,
};

use super::{
    Fault,
    desk::{Desk, Mail},
};

/// One name for all mails with the same trouble, and the words that made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cause {
    pub name: String,
    pub words: Option<String>,
}

const EARLIER_TEXTS: usize = 50;
const SHARED_SENTENCES: usize = 2;

pub fn of(at: usize, desk: &Desk) -> Result<Vec<Cause>, Fault> {
    let mail = &desk.mails[at];
    let mut causes = raised(mail, desk)?;
    for cause in missing(mail, causes.is_empty(), desk)? {
        if !causes.iter().any(|known| known.name == cause.name) {
            causes.push(cause);
        }
    }
    Ok(causes)
}

/// Whether the causes fit the place. Mail in a case or with a decision stands
/// where that says.
pub fn is_explained(mail: &Mail, causes: &[Cause]) -> bool {
    let is_settled = mail
        .placement
        .reasons
        .iter()
        .any(|reason| matches!(reason.rule, Rule::Case | Rule::Decision));
    match mail.placement.place {
        Place::NeedsMe | Place::Unclear => !causes.is_empty(),
        _ => causes.is_empty() || is_settled,
    }
}

fn cause(name: impl Into<String>) -> Cause {
    Cause {
        name: name.into(),
        words: None,
    }
}

fn raised(mail: &Mail, desk: &Desk) -> Result<Vec<Cause>, Fault> {
    let mut causes: Vec<Cause> = Vec::new();
    for reason in &mail.placement.reasons {
        let found = match (reason.rule, &reason.value) {
            (Rule::NewText, value) => cause(format!("R5 {}: {}", age(value), matters(mail, desk)?)),
            // They only go with another reason of the same rule.
            (Rule::MyThread, ReasonValue::AnswerTo(_))
            | (Rule::KnownPerson, ReasonValue::TimesWritten(_)) => continue,
            (Rule::Case, _) => cause("joins a case"),
            (rule, _) if rule.raises() => Cause {
                name: name_of(reason, mail),
                words: words_of(reason, mail),
            },
            _ => continue,
        };
        // Several words of one kind in a mail are one cause.
        if !causes.iter().any(|known| known.name == found.name) {
            causes.push(found);
        }
    }
    Ok(causes)
}

fn age(value: &ReasonValue) -> &'static str {
    match value {
        ReasonValue::Undecided { .. } => "undecided text, seen before",
        ReasonValue::ChangedText => "changed text",
        _ => "text never seen before",
    }
}

/// Why new texts of this sender are watched.
fn matters(mail: &Mail, desk: &Desk) -> Result<String, Fault> {
    let kind = mail.facts.kind;
    if kind == MailKind::Infrastructure {
        return Ok("this mail is about servers".into());
    }
    let is_marked = match &mail.facts.sender.party {
        Party::Organisation(id) => desk
            .work
            .organisation(id.as_str())?
            .is_some_and(|organisation| organisation.sends_infrastructure),
        Party::Person(_) => false,
    };
    let why = if is_marked {
        "earlier mail of the sender was about servers"
    } else {
        "important organisation"
    };
    Ok(format!("{why}, this one is {kind:?}"))
}

fn name_of(reason: &Reason, mail: &Mail) -> String {
    let finding = finding_at(reason, &mail.facts);
    match (reason.rule, finding.map(|finding| &finding.what)) {
        (Rule::Loss, _) => match loss_at(reason, &mail.facts) {
            Some(loss) => format!("R2 loss: {loss:?}"),
            None => "R2 loss".into(),
        },
        (Rule::DateAndRequest, _) => "R3 date".into(),
        (Rule::MyThread, _) => format!("R1 my thread: {}", value_name(&reason.value)),
        (Rule::KnownPerson, _) => format!("R4 known person: {}", value_name(&reason.value)),
        (rule, _) => format!("{rule:?}: {}", value_name(&reason.value)),
    }
}

/// The kind of a value without its content.
fn value_name(value: &ReasonValue) -> String {
    let text = format!("{value:?}");
    let end = text.find(['(', '{', ' ']).unwrap_or(text.len());
    match value {
        ReasonValue::NotRead(gap) => format!("NotRead {}", gap_name(gap)),
        ReasonValue::StandsIn(section) => format!("stands in {section:?}"),
        _ => text[..end].to_owned(),
    }
}

fn gap_name(gap: &letter_core::Gap) -> String {
    let text = format!("{gap:?}");
    let end = text.find('(').unwrap_or(text.len());
    text[..end].to_owned()
}

fn finding_at<'a>(reason: &Reason, facts: &'a Facts) -> Option<&'a Finding> {
    let source = reason.source?;
    let mut findings = facts.text.findings.iter();
    findings.find(|finding| finding.source == source)
}

fn loss_at(reason: &Reason, facts: &Facts) -> Option<Loss> {
    let source = reason.source?;
    let mut findings = facts.text.findings.iter();
    findings.find_map(|finding| match finding.what {
        What::Loss(loss) if finding.source == source => Some(loss),
        _ => None,
    })
}

fn words_of(reason: &Reason, mail: &Mail) -> Option<String> {
    let source = reason.source?;
    let text = mail.evidence.content.text_of(source.part)?;
    let words = text.get(source.start..source.end)?;
    Some(words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Conditions of step 6 that the mail does not meet, whatever the rules said.
fn missing(mail: &Mail, is_unraised: bool, desk: &Desk) -> Result<Vec<Cause>, Fault> {
    let facts = &mail.facts;
    let mut causes = Vec::new();
    for gap in &facts.gaps {
        causes.push(cause(format!("not read: {}", gap_name(gap))));
    }
    let says = |value: &ReasonValue| {
        let mut reasons = mail.placement.reasons.iter();
        reasons.any(|reason| reason.value == *value)
    };
    if says(&ReasonValue::ChangedText) {
        causes.push(cause("differs from a decided text"));
    }
    if says(&ReasonValue::UrgentBulk) {
        causes.push(cause("bulk mail with words of a loss or a date"));
    }
    if let Some(found) = counted(mail, |what| *what == What::Withdrawn) {
        causes.push(quoted("a loss that the mail takes back", found, mail));
    }
    let is_understood = facts.text.language.is_some();
    if facts.answers.is_some() {
        let is_receipt = matches!(
            facts.text.automatic,
            Some(AutomaticAnswer::Receipt | AutomaticAnswer::Absence)
        );
        if !is_understood && !is_receipt {
            causes.push(cause("language not known"));
        }
        return Ok(causes);
    }
    if !is_understood {
        causes.push(cause("language not known"));
    }
    match facts.sender.standing {
        Standing::Proven => {}
        Standing::NotConfirmed => causes.push(cause("sender not confirmed")),
        Standing::Contradicted => causes.push(cause("sender contradicted")),
    }
    let is_person = matches!(facts.sender.relation, Relation::KnownPerson { .. });
    // The address of a desk is not taken for a person. The library does not
    // say so, but nothing else can hold such a mail back.
    let is_desk = mail.placement.place == Place::Unclear && is_unraised && causes.is_empty();
    if is_person && !is_desk {
        return Ok(causes);
    }
    if is_newsletter(mail) {
        causes.extend(of_newsletter(mail, desk)?);
        return Ok(causes);
    }
    if !facts.sender.relation.is_known() {
        let before = desk
            .work
            .party(&facts.sender.party, mail.evidence.seen_from())?;
        causes.push(cause(match before.count {
            0 => "sender new: first mail",
            _ => "sender new: fewer than 3 confirmed mails in 14 days",
        }));
    }
    if let Some(found) = question(mail) {
        causes.push(quoted("question, request or demand", found, mail));
    }
    if let Some(found) = counted(mail, |what| *what == What::Notable) {
        causes.push(quoted("words about a day ahead", found, mail));
    }
    Ok(causes)
}

fn of_newsletter(mail: &Mail, desk: &Desk) -> Result<Vec<Cause>, Fault> {
    let mut causes = Vec::new();
    if let Some(found) = counted(mail, |what| *what == What::Demand) {
        causes.push(quoted("newsletter: demand", found, mail));
    }
    let party = &mail.facts.sender.party;
    let texts = desk
        .work
        .texts_of(party, mail.evidence.seen_from(), EARLIER_TEXTS)?;
    let has_pattern = mail.facts.prints.iter().any(|print| {
        texts.iter().any(|known| {
            let shared = |it: &&u64| known.print.sentences.contains(it);
            print.sentences.iter().filter(shared).count() >= SHARED_SENTENCES
        })
    });
    let is_provider = match party {
        Party::Organisation(id) => desk
            .work
            .organisation(id.as_str())?
            .is_some_and(|organisation| organisation.sends_infrastructure),
        Party::Person(_) => false,
    };
    if let Some(found) = counted(mail, |what| *what == What::Notable)
        && (is_provider || !has_pattern)
    {
        causes.push(quoted("newsletter: words about a day ahead", found, mail));
    }
    let asks = |what: &What| matches!(what, What::Question | What::Request);
    if let Some(found) = counted(mail, asks).filter(|_| !has_pattern) {
        let name = "newsletter: question or request, unlike earlier ones";
        causes.push(quoted(name, found, mail));
    }
    Ok(causes)
}

fn is_newsletter(mail: &Mail) -> bool {
    let bulk = &mail.evidence.content.bulk;
    let is_report = counted(mail, |what| *what == What::Loss(Loss::Fault)).is_some();
    !is_report
        && (bulk.list_id.is_some() || bulk.unsubscribe.is_some())
        && matches!(
            mail.facts.kind,
            MailKind::Newsletter | MailKind::Advert | MailKind::Social
        )
}

fn question(mail: &Mail) -> Option<&Finding> {
    let is_for_me = mail.facts.is_addressed_to_me || mail.facts.recipients <= 3;
    let asks = |what: &What| matches!(what, What::Question | What::Request | What::Demand);
    counted(mail, asks).filter(|_| is_for_me)
}

fn counted(mail: &Mail, wanted: impl Fn(&What) -> bool) -> Option<&Finding> {
    let mut findings = mail.facts.text.findings.iter();
    findings.find(|finding| finding.counts && wanted(&finding.what))
}

fn quoted(name: &str, finding: &Finding, mail: &Mail) -> Cause {
    let text = mail.evidence.content.text_of(finding.source.part);
    let words = text.and_then(|text| text.get(finding.source.start..finding.source.end));
    Cause {
        name: name.to_owned(),
        words: words.map(|words| words.split_whitespace().collect::<Vec<_>>().join(" ")),
    }
}
