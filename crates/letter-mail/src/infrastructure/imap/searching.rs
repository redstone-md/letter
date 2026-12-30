//! Questions with words of the user, in the charset that the server reads.

use async_imap::imap_proto::{MailboxDatum, Response, ResponseCode, Status};
use encoding_rs::{Encoding, UTF_8};

use super::{
    connection::ImapConnection,
    criteria::{Criteria, Part},
    exchange::Literal,
};
use crate::domain::error::MailError;

/// Longer texts are sent as literals. Servers limit the length of a line.
const LONGEST_QUOTED: usize = 200;

/// The answer to one question about the open folder.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Hits {
    /// In ascending order.
    Uids(Vec<u32>),
    /// The server reads no charset that has these letters.
    UnreadableWords,
}

impl ImapConnection {
    /// Asks the server for messages of the open folder.
    pub(crate) async fn look_for(&mut self, criteria: &Criteria) -> Result<Hits, MailError> {
        let known = match self.search_charset {
            learned if criteria.fits(learned) => learned,
            _ => UTF_8,
        };
        let refused = match self.ask(criteria, known).await? {
            Asked::Answered(uids) => return Ok(Hits::Uids(uids)),
            Asked::OtherCharset(offered) => offered,
        };
        let labels = refused.iter().map(|label| label.as_bytes());
        for charset in labels.filter_map(Encoding::for_label) {
            if charset == known || !criteria.fits(charset) {
                continue;
            }
            if let Asked::Answered(uids) = self.ask(criteria, charset).await? {
                self.search_charset = charset;
                return Ok(Hits::Uids(uids));
            }
        }
        Ok(Hits::UnreadableWords)
    }

    async fn ask(
        &mut self,
        criteria: &Criteria,
        charset: &'static Encoding,
    ) -> Result<Asked, MailError> {
        let question = Question::new(criteria, charset);
        let literals: Vec<Literal<'_>> = question
            .literals
            .iter()
            .map(|(bytes, behind)| (bytes.as_slice(), behind.as_str()))
            .collect();
        let mut found = Vec::new();
        let mut offered = None;
        let asked =
            self.exchange_literals(&question.command, &literals, |response| match response {
                Response::MailboxData(MailboxDatum::Search(uids)) => found.extend_from_slice(uids),
                Response::Done {
                    status: Status::No | Status::Bad,
                    outcome,
                    ..
                } => {
                    if let Some(ResponseCode::BadCharset(charsets)) = &outcome.code {
                        let charsets = charsets.iter().flatten();
                        offered = Some(charsets.map(ToString::to_string).collect());
                    }
                }
                _ => {}
            });
        let asked = asked.await;
        if let Some(offered) = offered {
            return Ok(Asked::OtherCharset(offered));
        }
        asked?;
        found.sort_unstable();
        found.dedup();
        Ok(Asked::Answered(found))
    }
}

enum Asked {
    Answered(Vec<u32>),
    /// Refused, with the charsets that the server reads, as far as it says so.
    OtherCharset(Vec<String>),
}

/// A command with everything that cannot stand in its line.
struct Question {
    command: String,
    literals: Vec<(Vec<u8>, String)>,
}

impl Question {
    fn new(criteria: &Criteria, charset: &'static Encoding) -> Self {
        let mut question = Self {
            command: "UID SEARCH".into(),
            literals: Vec::new(),
        };
        // Servers that know no charset at all still answer plain words.
        if !criteria.is_ascii() {
            question.add(&format!("CHARSET {}", charset.name()));
        }
        for part in &criteria.parts {
            match part {
                Part::Key(key) => question.add(key),
                Part::Text(text) if text.is_ascii() && text.len() <= LONGEST_QUOTED => {
                    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
                    question.add(&format!("\"{text}\""));
                }
                Part::Text(text) => {
                    let bytes = charset.encode(text).0.into_owned();
                    question.literals.push((bytes, String::new()));
                }
            }
        }
        question
    }

    fn add(&mut self, words: &str) {
        let line = match self.literals.last_mut() {
            Some((_, behind)) => behind,
            None => &mut self.command,
        };
        line.push(' ');
        line.push_str(words);
    }
}

impl Criteria {
    fn is_ascii(&self) -> bool {
        self.parts.iter().all(|part| match part {
            Part::Key(_) => true,
            Part::Text(text) => text.is_ascii(),
        })
    }

    /// Whether a charset has all letters of the question. UTF-8 was tried
    /// before any other, and the wide ones cannot stand in a command.
    fn fits(&self, charset: &'static Encoding) -> bool {
        charset != UTF_8
            && charset.output_encoding() == charset
            && self.parts.iter().all(|part| match part {
                Part::Key(_) => true,
                Part::Text(text) => !charset.encode(text).2,
            })
    }
}
