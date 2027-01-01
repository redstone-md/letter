//! Names for groups and reasons that hold no word of any mail.

use letter_attention::{Reason, ReasonValue, Rule, UnclearGroup};
use letter_core::Gap;

/// Why mail stands on one line in Unclear, or on a line of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sort {
    UnconfirmedUrgent,
    UrgentBulk,
    UnknownText,
    FirstSeen,
    NewPeople,
    NewServices,
    Unnoticed,
    Doubted,
    BulkMail,
    Alone,
}

impl Sort {
    pub fn of(group: Option<&UnclearGroup>) -> Self {
        match group {
            Some(UnclearGroup::Text(_)) => Self::UnknownText,
            Some(UnclearGroup::FirstSeen(_)) => Self::FirstSeen,
            Some(UnclearGroup::UnconfirmedUrgent) => Self::UnconfirmedUrgent,
            Some(UnclearGroup::UrgentBulk) => Self::UrgentBulk,
            Some(UnclearGroup::BulkMail) => Self::BulkMail,
            Some(UnclearGroup::NewPeople) => Self::NewPeople,
            Some(UnclearGroup::NewServices) => Self::NewServices,
            Some(UnclearGroup::Unnoticed) => Self::Unnoticed,
            Some(UnclearGroup::Doubted) => Self::Doubted,
            None => Self::Alone,
        }
    }

    /// Below `dry_run.sort` in the language files.
    pub fn key(self) -> &'static str {
        match self {
            Self::UnconfirmedUrgent => "unconfirmed_urgent",
            Self::UrgentBulk => "urgent_bulk",
            Self::UnknownText => "unknown_text",
            Self::FirstSeen => "first_seen",
            Self::NewPeople => "new_people",
            Self::NewServices => "new_services",
            Self::Unnoticed => "unnoticed",
            Self::Doubted => "doubted",
            Self::BulkMail => "bulk_mail",
            Self::Alone => "alone",
        }
    }
}

/// Below `dry_run.reason` in the language files.
pub fn reason_key(reason: &Reason) -> &'static str {
    if reason.rule == Rule::UsualText {
        return "usual_text";
    }
    match &reason.value {
        ReasonValue::Quote(_) if reason.rule == Rule::Loss => "loss",
        ReasonValue::Quote(_) if reason.rule == Rule::OddFigure => "odd_figure",
        ReasonValue::Quote(_) if reason.rule == Rule::NewAddress => "new_address",
        ReasonValue::Quote(_) if reason.rule == Rule::SecondOpinion => "second_opinion",
        ReasonValue::Quote(_) => "date",
        ReasonValue::AnswerTo(_) => "answer",
        ReasonValue::AwaitedAnswer => "awaited_answer",
        ReasonValue::AutomaticAnswer => "automatic_answer",
        ReasonValue::AsksQuestion | ReasonValue::AsksFor => "question",
        ReasonValue::TimesWritten(_) => "known_person",
        ReasonValue::NeverSentBefore => "never_sent_before",
        ReasonValue::Undecided { .. } => "undecided",
        ReasonValue::OpenFor { .. } => "open_too_long",
        ReasonValue::Flapping { .. } | ReasonValue::ManyAtOnce { .. } => "broken_pattern",
        ReasonValue::NotDelivered(_) => "not_delivered",
        ReasonValue::Names(_) => "names_yours",
        ReasonValue::Invitation(_) => "invitation",
        ReasonValue::InvitationCancelled => "invitation_cancelled",
        ReasonValue::NotRead(gap) => gap_key(gap),
        ReasonValue::StandsIn(_) => "quoted_part",
        ReasonValue::SenderNotConfirmed => "not_confirmed",
        ReasonValue::SenderContradicted => "contradicted",
        ReasonValue::FirstMail => "first_mail",
        ReasonValue::ForwardedByYou => "forwarded_by_you",
        ReasonValue::NoSenderCheck => "no_sender_check",
        ReasonValue::UrgentBulk => "urgent_bulk",
        ReasonValue::FoundInSpam => "found_in_spam",
        ReasonValue::JoinsCase => "joins_case",
        ReasonValue::SaysClosed => "says_closed",
        ReasonValue::YouDecided { .. } => "you_decided",
        ReasonValue::ChangedText => "changed_text",
        ReasonValue::SpamWords(_) => "spam_words",
        ReasonValue::SpamSign(_) => "spam_signs",
        ReasonValue::Newsletter => "newsletter",
        ReasonValue::KnownOrganisation => "known_organisation",
        ReasonValue::AsksNothing => "asks_nothing",
        ReasonValue::NotAnalysed => "not_analysed",
        ReasonValue::OtherLanguage => "other_language",
    }
}

fn gap_key(gap: &Gap) -> &'static str {
    match gap {
        Gap::TextMissing => "text_missing",
        Gap::MiddleMissing | Gap::Cut | Gap::TooLarge => "long_text",
        Gap::File(_) => "file_not_read",
        Gap::Encrypted => "encrypted",
        Gap::BrokenCalendar => "broken_calendar",
        Gap::Unreadable => "unreadable",
    }
}
