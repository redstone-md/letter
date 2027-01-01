//! Which case a message opens, joins or changes.

use chrono::{DateTime, Utc};
use letter_core::{CalendarMethod, MessageKey, PortError};

mod draft;
mod matter;
mod outgrown;
mod reminded;
mod repeated;
mod update;

use draft::replied_title;
pub(crate) use draft::{draft, repeats_title, title};
pub(crate) use outgrown::is_outgrown;
use reminded::reminded_of;
pub(crate) use repeated::is_known_failure;
use repeated::{failed_again, failed_work};
pub(crate) use update::update;

use crate::{
    model::{
        case::{Case, CaseState},
        evidence::Evidence,
        facts::Facts,
        finding::What,
        parties::Party,
        sender::{Relation, Standing},
    },
    ports::ledger::Ledger,
};

/// Messages of a thread that are looked at, the newest first.
const MAX_THREAD: usize = 50;
/// Case numbers of one message that are looked up.
const MAX_NUMBERS: usize = 5;

/// How a message is tied to a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tie {
    /// It was analysed before and stands in the case already.
    Member,
    /// The same message reached another account.
    Copy,
    Thread,
    /// The same case number from the same organisation.
    Number,
    Invitation,
    /// The person who was asked writes in a new thread.
    Person,
    /// A reply under the title of the case that does not name the mail it answers.
    Title,
    /// One more report of a program about work that failed already.
    Repeat,
    /// The next reminder about the same domain, project or invoice.
    Reminder,
}

pub(crate) struct Joined {
    pub case: Case,
    pub tie: Tie,
}

impl Joined {
    pub fn find(
        evidence: &Evidence,
        facts: &Facts,
        ledger: &dyn Ledger,
    ) -> Result<Option<Self>, PortError> {
        if let Some(case) = ledger.case_of(&evidence.key)? {
            return Ok(Some(Self {
                case,
                tie: Tie::Member,
            }));
        }
        let invitation = facts.appointment.as_ref().filter(|part| {
            matches!(
                part.method,
                CalendarMethod::Request | CalendarMethod::Cancel
            )
        });
        if let Some(part) = invitation.filter(|part| !part.uid.is_empty())
            && let Some(case) = ledger.case_of_invitation(&part.uid)?
        {
            return Ok(Some(Self::other(case, &evidence.key, Tie::Invitation)));
        }
        let numbers = numbers(facts);
        for number in numbers.iter().take(MAX_NUMBERS) {
            if let Some(case) = ledger.case_numbered(&facts.sender.party, number)? {
                // The thread proves more than a number, which anybody can copy.
                let is_in_thread = thread(evidence).any(|key| case.messages.contains(key));
                let tie = if is_in_thread {
                    Tie::Thread
                } else {
                    Tie::Number
                };
                return Ok(Some(Self::other(case, &evidence.key, tie)));
            }
        }
        if let Some(case) = case_of_thread(evidence, &numbers, ledger)? {
            return Ok(Some(Self::other(case, &evidence.key, Tie::Thread)));
        }
        if is_from_known_person(facts) && numbers.is_empty() {
            if let Some(case) = waiting_for(facts, ledger)? {
                return Ok(Some(Self::other(case, &evidence.key, Tie::Person)));
            }
            if let Some(case) = open_under_title(evidence, facts, ledger)? {
                return Ok(Some(Self::other(case, &evidence.key, Tie::Title)));
            }
        }
        if let Some(case) = failed_again(evidence, facts, &numbers, ledger)? {
            return Ok(Some(Self::other(case, &evidence.key, Tie::Repeat)));
        }
        let reminded = reminded_of(evidence, facts, &numbers, ledger)?;
        Ok(reminded.map(|case| Self::other(case, &evidence.key, Tie::Reminder)))
    }

    /// The same message in another account, looked for before a second case
    /// would be opened for it.
    pub fn find_copy(
        evidence: &Evidence,
        since: DateTime<Utc>,
        ledger: &dyn Ledger,
    ) -> Result<Option<Self>, PortError> {
        let case = ledger.case_of_copy(&evidence.key, since)?;
        Ok(case.map(|case| Self {
            case,
            tie: Tie::Copy,
        }))
    }

    fn other(case: Case, key: &MessageKey, tie: Tie) -> Self {
        let is_copy = case.messages.iter().any(|member| is_copy(member, key));
        Self {
            case,
            tie: if is_copy { Tie::Copy } else { tie },
        }
    }

    /// The message was in the case before the user settled it, so it cannot
    /// bring it back.
    pub fn is_known_news(&self) -> bool {
        matches!(self.tie, Tie::Member | Tie::Copy)
    }
}

/// What a later mail must be about to belong to the case of this one.
fn matter(evidence: &Evidence, facts: &Facts) -> Option<String> {
    matter::matter(evidence, facts).or_else(|| failed_work(evidence, facts))
}

/// The case numbers of the new text.
pub(crate) fn numbers(facts: &Facts) -> Vec<String> {
    let mut numbers: Vec<String> = Vec::new();
    for finding in facts.text.findings.iter().filter(|finding| finding.counts) {
        if let What::CaseNumber(number) = &finding.what
            && !numbers.contains(number)
        {
            numbers.push(number.clone());
        }
    }
    numbers
}

/// The other messages of the thread, the answered one first, then the newest.
fn thread(evidence: &Evidence) -> impl Iterator<Item = &MessageKey> {
    let answered = evidence.thread.answers.iter().map(|sent| &sent.key);
    answered.chain(evidence.thread.members.iter().rev().take(MAX_THREAD))
}

/// Some systems put every notice into one thread. A different number is a
/// different case there.
fn case_of_thread(
    evidence: &Evidence,
    numbers: &[String],
    ledger: &dyn Ledger,
) -> Result<Option<Case>, PortError> {
    for key in thread(evidence) {
        let Some(case) = ledger.case_of(key)? else {
            continue;
        };
        let is_other_case = case
            .content
            .case_number
            .as_ref()
            .is_some_and(|number| !numbers.is_empty() && !numbers.contains(number));
        if !is_other_case {
            return Ok(Some(case));
        }
    }
    Ok(None)
}

fn is_from_known_person(facts: &Facts) -> bool {
    matches!(facts.sender.relation, Relation::KnownPerson { .. })
        && facts.sender.standing == Standing::Proven
        && !facts.is_bulk
        && facts.text.automatic.is_none()
}

/// "Re: Checkout is down" from the person whose case has this title. Some mail
/// programs leave out which mail they answer.
fn open_under_title(
    evidence: &Evidence,
    facts: &Facts,
    ledger: &dyn Ledger,
) -> Result<Option<Case>, PortError> {
    let Some(title) = replied_title(&evidence.content) else {
        return Ok(None);
    };
    let open = ledger.cases(CaseState::NeedsMe, DateTime::<Utc>::MAX_UTC)?;
    Ok(open
        .into_iter()
        .find(|case| case.content.party == facts.sender.party && case.content.title == title))
}

/// A case that waits for exactly this person, who answers in a new thread.
fn waiting_for(facts: &Facts, ledger: &dyn Ledger) -> Result<Option<Case>, PortError> {
    let waiting = ledger.cases(CaseState::Later, DateTime::<Utc>::MAX_UTC)?;
    Ok(waiting.into_iter().find(|case| {
        let content = &case.content;
        content.case_number.is_none()
            && content.party == facts.sender.party
            && (matches!(content.party, Party::Person(_)) || content.who == facts.sender.name)
    }))
}

/// Keys made from Message-ID, Date and From are equal in every account.
fn is_copy(one: &MessageKey, other: &MessageKey) -> bool {
    let (one, other) = (one.to_string(), other.to_string());
    match (one.split_once('|'), other.split_once('|')) {
        (Some((one, _)), Some((other, _))) => !one.starts_with("gm:") && one == other,
        _ => false,
    }
}
