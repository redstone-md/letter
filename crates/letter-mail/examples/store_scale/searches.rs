use letter_accounts::AccountId;
use letter_mail::{MailError, MailStore, SearchQuery, SearchResults};

use crate::measure::{PAGE, time};

/// Words of the invented vocabulary: often used ones, rare ones and others
/// with mistakes.
const TYPED: [&str; 27] = [
    "k",
    "ka",
    "ser",
    "karo",
    "karo ver",
    "ka karoser",
    "s17@host17.example",
    "karosrever",
    "роласт",
    "kaorserver karo",
    "karo in:inbox is:unread",
    "from:ka karoser",
    "from:s17 after:2024",
    "case:4711",
    "has:file",
    "has:amount type:money",
    "place:unclear",
    "is:unread",
    "is:unread in:spam",
    "is:answered",
    "is:starred",
    "in:trash before:2019 has:file",
    "karo is:starred has:invitation",
    "лфкщ",
    "xkaroser xromiser xverabka xtikkaro xnetdomka xingtaro xserverka xabtikro xdomnetka xkaverro",
    "nobodykaroserverab nowherekaromiserta nothingverabtikka neverkaroserdomnet",
    "karo ver is:starred has:invitation place:quiet type:travel in:trash is:unread has:picture",
];

/// What the search field does after each key: the first page of 100 with its
/// count, files and everything it says beside them.
pub fn measure(store: &MailStore, small: &AccountId) -> Result<(), MailError> {
    for typed in TYPED {
        time(&format!("find {typed:?}"), || {
            let (query, _) = SearchQuery::parse(typed, &[]);
            store.find(&query, PAGE).map(|results| summary(&results))
        })?;
    }
    for word in ["ser", "karo"] {
        time(&format!("search {word:?} in the smallest account"), || {
            let found = store.search(Some(small), word, PAGE)?;
            Ok(found.len())
        })?;
    }
    Ok(())
}

fn summary(results: &SearchResults) -> String {
    let more = if results.has_more { "+" } else { "" };
    let words: Vec<&str> = results
        .corrected
        .iter()
        .flat_map(|correction| correction.instead.iter().map(String::as_str))
        .collect();
    format!(
        "{}{more} in {} accounts, {} files, instead {words:?}, layout {:?}",
        results.total,
        results.accounts.len(),
        results.files.len(),
        results.other_layout,
    )
}
