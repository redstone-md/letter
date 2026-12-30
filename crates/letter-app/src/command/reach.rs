//! How far a search could see.

use letter_mail::{FolderRole, SearchReach, SearchResults};
use rust_i18n::t;

use crate::{
    session::{Mailbox, Session},
    shared::{
        dates::DateLabel,
        plural::{grouped, plural},
    },
};

/// Accounts that are behind and named; the others are counted.
const NAMED: usize = 2;

/// The line below the results: which accounts were searched and what of them
/// is missing here.
pub fn reach_words(results: &SearchResults, session: &Session) -> String {
    let reach = &results.reach;
    let last_read = |one: &SearchReach| {
        let mailbox = session.health.mailbox(&one.account);
        let last = mailbox.and_then(Mailbox::last_read);
        last.or(one.compared_at)
    };
    let is_current =
        |one: &SearchReach| last_read(one).is_some() && session.health.is_read(&one.account);
    let read = reach.iter().filter(|one| is_current(one)).count();
    let mut words = vec![if read == reach.len() {
        plural("command.reach.all", reach.len() as u64)
    } else {
        t!("command.reach.some", read = read, total = reach.len()).into_owned()
    }];
    let behind: Vec<_> = reach.iter().filter(|one| !is_current(one)).collect();
    for one in behind.iter().take(NAMED) {
        let name = session.name_of_account(&one.account);
        words.push(match last_read(one) {
            Some(time) => {
                let time = DateLabel::new(time).since();
                t!("command.reach.until", account = name, time = time).into_owned()
            }
            None => t!("command.reach.never", account = name).into_owned(),
        });
    }
    if behind.len() > NAMED {
        let count = behind.len() - NAMED;
        words.push(t!("command.reach.more", count = count).into_owned());
    }
    let sum = |count: fn(&SearchReach) -> u64| reach.iter().map(count).sum::<u64>();
    words.extend(texts_words(reach));
    for (key, count) in [
        ("command.reach.missing", sum(|one| one.missing)),
        ("command.reach.folders", sum(|one| one.folders_not_compared)),
        ("command.reach.cut", sum(|one| one.cut)),
        ("command.reach.unreadable", sum(|one| one.unreadable)),
        ("command.reach.not_analysed", sum(|one| one.not_analysed)),
    ] {
        if count > 0 {
            words.push(plural(key, count));
        }
    }
    words.join(" ")
}

/// Which mail was searched by subject and people only: all before a date, or so
/// many in some folders.
fn texts_words(reach: &[SearchReach]) -> Option<String> {
    let without: Vec<_> = reach.iter().filter(|one| one.without_text() > 0).collect();
    let dates: Option<Vec<_>> = without.iter().map(|one| one.texts_since).collect();
    if let Some(dates) = dates {
        let date = DateLabel::new(dates.into_iter().max()?).beginning();
        return Some(t!("command.reach.texts", date = date).into_owned());
    }
    let counts = without.iter().flat_map(|one| &one.only_headers);
    let mut folders: Vec<(FolderRole, u64)> = Vec::new();
    for (role, count) in counts {
        match folders.iter_mut().find(|(known, _)| known == role) {
            Some((_, sum)) => *sum += count,
            None => folders.push((*role, *count)),
        }
    }
    folders.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let named = folders.iter().map(|(role, count)| {
        let folder = match role {
            FolderRole::Other => t!("command.reach.other_folders"),
            role => t!(format!("folder.{}", role.as_str())),
        };
        format!("{folder}: {}", grouped(*count))
    });
    let folders = named.collect::<Vec<_>>().join(", ");
    Some(t!("command.reach.only_headers", folders = folders).into_owned())
}

/// Nothing was found, and what is looked for may be on its way.
pub fn lacks_mail(results: &SearchResults) -> bool {
    let is_behind = |one: &SearchReach| one.missing + one.without_text() > 0;
    results.total == 0 && results.reach.iter().any(is_behind)
}

/// Said when nothing was found. The line below says in which accounts.
pub fn nothing_words(results: &SearchResults) -> String {
    let nothing = match results.reach.iter().filter_map(|one| one.oldest).min() {
        Some(date) => {
            let from = DateLabel::new(date).beginning();
            t!("command.nothing_since", from = from)
        }
        None => t!("command.nothing"),
    };
    if !lacks_mail(results) {
        return nothing.into_owned();
    }
    let missing: u64 = results.reach.iter().map(|one| one.missing).sum();
    let words = [
        t!("command.nothing_yet").into_owned(),
        if missing > 0 {
            plural("command.reach.missing", missing)
        } else {
            t!("command.texts_on_the_way").into_owned()
        },
        t!("command.looks_again").into_owned(),
    ];
    words.join(" ")
}
