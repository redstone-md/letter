//! Between the text of the protocol and values.

use async_imap::{
    error::Error,
    imap_proto::{
        AttributeValue, BodyStructure, MessageSection, RequestId, Response, SectionPath, Status,
    },
};
use chrono::{DateTime, Utc};

use crate::domain::{error::MailError, health::FailureKind};

/// The format of `INTERNALDATE` (RFC 3501, 9, `date-time`).
const DATE_TIME: &str = "%d-%b-%Y %H:%M:%S %z";

/// What a server said when it refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Refusal {
    /// The code that stands in brackets before the text, in capitals.
    code: String,
    text: String,
}

impl Refusal {
    pub fn new(information: &str) -> Self {
        let information = information.trim();
        let coded = information
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'));
        let (code, text) = coded.unwrap_or(("", information));
        Self {
            code: code.to_uppercase(),
            text: text.trim().to_owned(),
        }
    }

    /// The library reports refusals as `code: …, info: Some("[CODE] text")`.
    /// Users need the text alone.
    pub fn from_library(reason: &str) -> Self {
        let text = reason
            .split_once("Some(\"")
            .and_then(|(_, rest)| rest.split_once("\")"))
            .map_or(reason, |(text, _)| text);
        Self::new(text)
    }

    /// The reasons that a server gives with any command.
    fn general_kind(&self) -> Option<FailureKind> {
        let text = self.text.to_lowercase();
        let says = |words: &[&str]| words.iter().any(|word| text.contains(word));
        // Too many wrong passwords, not too many connections.
        if says(&["too many"]) && says(&["login failure", "failed", "attempt"]) {
            return Some(FailureKind::SlowedDown);
        }
        if says(&["too many"]) && says(&["connection", "session", "login"])
            || says(&["maximum number of connections", "connection limit"])
        {
            return Some(FailureKind::TooManyConnections);
        }
        if ["THROTTLED", "LIMIT"].contains(&self.code.as_str())
            || says(&[
                "bandwidth limit",
                "throttl",
                "rate limit",
                "try again later",
            ])
        {
            return Some(FailureKind::SlowedDown);
        }
        if self.code == "OVERQUOTA" {
            return Some(FailureKind::MailboxFull);
        }
        None
    }

    /// The meaning of a refused login. What is not understood counts as a
    /// refused password, because guessing on would lock the account.
    pub fn of_login(self) -> MailError {
        // "Try again later" beside this code is meant for the user.
        if self.code == "AUTHENTICATIONFAILED" {
            return MailError::Authentication(self.text);
        }
        // A failure inside the server says nothing about the password.
        let is_internal = ["UNAVAILABLE", "INUSE", "SERVERBUG"].contains(&self.code.as_str());
        let internal = is_internal.then_some(FailureKind::Other);
        match self.general_kind().or(internal) {
            Some(kind) => MailError::Busy {
                kind,
                reason: self.text,
            },
            None => MailError::Authentication(self.text),
        }
    }

    /// The meaning of any other refused command.
    pub fn of_command(self) -> MailError {
        match self.general_kind() {
            Some(kind) => MailError::Busy {
                kind,
                reason: self.text,
            },
            None => MailError::Refused(self.text),
        }
    }
}

/// `None` while the command goes on, else its result.
pub(super) fn end_of(response: &Response<'_>, tag: &RequestId) -> Option<Result<(), MailError>> {
    let (status, outcome) = match response {
        Response::Done {
            tag: answered,
            status,
            outcome,
        } if answered == tag => (status, outcome),
        _ => return farewell(response).map(Err),
    };
    Some(match status {
        Status::Ok | Status::PreAuth => Ok(()),
        Status::No | Status::Bad | Status::Bye => {
            Err(Refusal::new(outcome.information.as_deref().unwrap_or_default()).of_command())
        }
    })
}

/// The reason why the server ends the connection, when it does.
pub(super) fn farewell(response: &Response<'_>) -> Option<MailError> {
    let Response::Data {
        status: Status::Bye,
        outcome,
    } = response
    else {
        return None;
    };
    let words = outcome.information.as_deref().unwrap_or_default();
    Some(match Refusal::new(words).of_command() {
        // Without a known reason it is a lost connection, not a refusal.
        MailError::Refused(_) => Error::ConnectionLost.into(),
        busy => busy,
    })
}

/// The parts of a `FETCH` answer.
pub(super) struct Fetched<'a>(&'a [AttributeValue<'a>]);

impl<'a> Fetched<'a> {
    pub fn of(response: &'a Response<'a>) -> Option<Self> {
        match response {
            Response::Fetch(_, attributes) => Some(Self(attributes)),
            _ => None,
        }
    }

    pub fn uid(&self) -> Option<u32> {
        self.find(|value| match value {
            AttributeValue::Uid(uid) => Some(*uid),
            _ => None,
        })
    }

    pub fn size(&self) -> Option<u32> {
        self.find(|value| match value {
            AttributeValue::Rfc822Size(size) => Some(*size),
            _ => None,
        })
    }

    pub fn gmail_id(&self) -> Option<u64> {
        self.find(|value| match value {
            AttributeValue::GmailMsgId(id) => Some(*id),
            _ => None,
        })
    }

    /// Seen and flagged; `None` when the answer says nothing about flags.
    pub fn flags(&self) -> Option<(bool, bool)> {
        self.find(|value| match value {
            AttributeValue::Flags(flags) => {
                let has = |name: &str| flags.iter().any(|flag| flag.eq_ignore_ascii_case(name));
                Some((has("\\Seen"), has("\\Flagged")))
            }
            _ => None,
        })
    }

    pub fn internal_date(&self) -> Option<DateTime<Utc>> {
        let date = self.find(|value| match value {
            AttributeValue::InternalDate(date) => Some(date.as_ref()),
            _ => None,
        })?;
        let date = DateTime::parse_from_str(date.trim(), DATE_TIME).ok()?;
        Some(date.to_utc())
    }

    pub fn structure(&self) -> Option<&'a BodyStructure<'a>> {
        self.find(|value| match value {
            AttributeValue::BodyStructure(structure) => Some(structure),
            _ => None,
        })
    }

    pub fn header(&self) -> Option<&'a [u8]> {
        self.bytes(|section, _| matches!(section, Some(SectionPath::Full(MessageSection::Header))))
    }

    /// The message itself, or its beginning.
    pub fn body(&self) -> Option<&'a [u8]> {
        self.bytes(|section, _| section.is_none())
    }

    /// The header of one part.
    pub fn mime(&self) -> Option<&'a [u8]> {
        self.bytes(|section, _| {
            matches!(
                section,
                Some(SectionPath::Part(_, Some(MessageSection::Mime)))
            )
        })
    }

    /// The bytes of one part from its beginning, or from further on.
    pub fn part(&self, is_beginning: bool) -> Option<&'a [u8]> {
        self.bytes(|section, start| {
            matches!(section, Some(SectionPath::Part(_, None)))
                && (start.unwrap_or_default() == 0) == is_beginning
        })
    }

    fn bytes(
        &self,
        is_wanted: impl Fn(Option<&SectionPath>, Option<u32>) -> bool,
    ) -> Option<&'a [u8]> {
        self.find(|value| match value {
            AttributeValue::BodySection {
                section,
                index,
                data: Some(data),
            } if is_wanted(section.as_ref(), *index) => Some(data.as_ref()),
            _ => None,
        })
    }

    fn find<T>(&self, read: impl Fn(&'a AttributeValue<'a>) -> Option<T>) -> Option<T> {
        self.0.iter().find_map(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_refused_password_counts_as_one() {
        let kind = |words: &str| match Refusal::new(words).of_login() {
            MailError::Busy { kind, .. } => Some(kind),
            _ => None,
        };

        assert_eq!(kind("[AUTHENTICATIONFAILED] Invalid credentials"), None);
        assert_eq!(
            kind("[AUTHENTICATIONFAILED] Wrong password, try again later."),
            None
        );
        assert_eq!(
            kind("Too many login failures, please wait."),
            Some(FailureKind::SlowedDown)
        );
        assert_eq!(
            kind("Too many simultaneous connections. (Failure)"),
            Some(FailureKind::TooManyConnections)
        );
        assert_eq!(
            kind("[UNAVAILABLE] Temporary authentication failure."),
            Some(FailureKind::Other)
        );
        assert_eq!(
            kind("[OVERQUOTA] Account exceeded command or bandwidth limits."),
            Some(FailureKind::SlowedDown)
        );
    }
}
