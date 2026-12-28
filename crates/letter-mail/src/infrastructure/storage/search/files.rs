use letter_core::MessageContent;
use rusqlite::Connection;

use super::{expression::Term, plan::Plan};
use crate::{
    domain::{
        message::MessageId,
        query::{Chip, Content, FoundFile, SearchQuery},
    },
    infrastructure::storage::packing::unpack_json,
};

/// Which files of a message an answer names.
pub(super) struct WantedFiles {
    words: Vec<Term>,
    only_pictures: bool,
}

impl WantedFiles {
    /// `None` when the query says nothing about files.
    pub fn new(query: &SearchQuery, plan: &Plan) -> Option<Self> {
        let asks_for = |content| query.chips.contains(&Chip::Has(content));
        let only_pictures = asks_for(Content::Picture);
        let may_be_names = !plan.words.is_empty() && !plan.words.iter().any(Term::is_address);
        let is_wanted = may_be_names || only_pictures || asks_for(Content::File);
        is_wanted.then(|| Self {
            words: plan.words.clone(),
            only_pictures,
        })
    }

    /// The files of these messages, up to `limit`. The index only knows that
    /// the words stand in the names of all files together.
    pub fn read(
        &self,
        connection: &Connection,
        messages: &[i64],
        limit: usize,
    ) -> rusqlite::Result<Vec<FoundFile>> {
        let mut statement =
            connection.prepare_cached("SELECT envelope FROM contents WHERE message = ?1")?;
        let mut found = Vec::new();
        for id in messages {
            if found.len() >= limit {
                break;
            }
            let content: MessageContent =
                statement.query_row([id], |row| unpack_json(row, "envelope"))?;
            let wanted = content
                .attachments
                .into_iter()
                .enumerate()
                .filter(|(_, file)| {
                    let is_picture = file.media_type.starts_with("image/");
                    (is_picture || !self.only_pictures)
                        && self.words.iter().all(|word| word.stands_in(&file.name))
                });
            found.extend(wanted.map(|(index, file)| FoundFile {
                message: MessageId(*id),
                index,
                name: file.name,
                size: file.size,
            }));
        }
        found.truncate(limit);
        Ok(found)
    }
}
