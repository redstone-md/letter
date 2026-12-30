//! What the servers of the invented accounts answer to a search. Like real
//! ones they also find a word in the middle of another.

use letter_accounts::Account;
use letter_core::fold;
use letter_mail::{
    Chip, FolderRole, MailError, MailScope, MailStore, SearchQuery, ServerAnswer, ServerSearchError,
};

use super::world::UNIVERSITY;

/// Subjects that are looked through in the archive.
const LOOKED_THROUGH: usize = 2000;

pub fn ask_server(
    store: &MailStore,
    account: &Account,
    query: &SearchQuery,
    limit: usize,
) -> Result<ServerAnswer, ServerSearchError> {
    let is_known = |chip: &Chip| {
        use Chip::{After, Before, From, Person, To};
        matches!(chip, From(_) | To(_) | Person(_) | Before(_) | After(_))
    };
    if query.words.is_empty() && !query.chips.iter().any(is_known) {
        return Err(ServerSearchError::NothingToAsk);
    }
    if account.address == UNIVERSITY {
        let host = account.imap.host.clone();
        return Err(MailError::Timeout { host }.into());
    }
    let mut own = query.clone();
    own.chips.push(Chip::Account(account.id.clone()));
    let mut messages = store.find(&own, limit)?.messages;
    if query.chips.is_empty() {
        let archive = MailScope::Role {
            account: Some(account.id.clone()),
            role: FolderRole::Archive,
        };
        let words: Vec<_> = query.words.iter().map(|word| fold(word)).collect();
        let archive = store.list(&archive, LOOKED_THROUGH)?.into_iter();
        messages.extend(archive.filter(|mail| {
            let subject = fold(&mail.subject);
            words.iter().all(|word| subject.contains(&**word))
        }));
    }
    messages.sort_by_key(|mail| std::cmp::Reverse(mail.id));
    messages.dedup_by_key(|mail| mail.id);
    let has_more = messages.len() > limit;
    messages.truncate(limit);
    Ok(ServerAnswer {
        messages,
        has_more,
        ..ServerAnswer::default()
    })
}
