use std::{
    collections::HashMap,
    error::Error,
    fmt::Display,
    thread,
    time::{Duration, Instant},
};

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{MailKind, Place};
use letter_mail::{FolderRole, ListCursor, ListFilter, MailError, MailScope, MailStore};

use crate::searches;

pub const PAGE: usize = 100;
/// What the program reads for one list today.
const LIST: usize = 1000;
const REPEATS: usize = 9;

/// Prints the first time, which reads from the disk, and the middle one.
pub fn time<T: Display>(
    name: &str,
    mut work: impl FnMut() -> Result<T, MailError>,
) -> Result<(), MailError> {
    let first = Instant::now();
    let mut result = work()?;
    let first = first.elapsed();
    let mut times = Vec::with_capacity(REPEATS);
    for _ in 0..REPEATS {
        let start = Instant::now();
        result = work()?;
        times.push(start.elapsed());
    }
    times.sort();
    let milliseconds = |time: Duration| time.as_secs_f64() * 1e3;
    println!(
        "{name:<44} {:>9.2} ms {:>9.2} ms   {result}",
        milliseconds(first),
        milliseconds(times[REPEATS / 2])
    );
    Ok(())
}

pub fn measure(store: &MailStore) -> Result<(), Box<dyn Error>> {
    let account = AccountId::from_address("account0@example.org");
    let small = AccountId::from_address("account11@example.org");
    let role = |account: Option<&AccountId>, role| MailScope::Role {
        account: account.cloned(),
        role,
    };
    let place = |account: Option<&AccountId>, place| MailScope::Place {
        account: account.cloned(),
        place,
    };
    let all = role(None, FolderRole::Inbox);
    println!("{:<44} {:>12} {:>12}   result", "", "first", "median");

    let list = |scope: &MailScope, limit| store.list(scope, limit).map(|rows| rows.len());
    time("all inboxes, page of 100", || list(&all, PAGE))?;
    time("all inboxes, 1000 rows", || list(&all, LIST))?;
    let one = role(Some(&account), FolderRole::Inbox);
    time("one inbox, page of 100", || list(&one, PAGE))?;
    for (name, scope) in [
        ("place Needs me, page of 100", place(None, Place::NeedsMe)),
        ("place Unclear, page of 100", place(None, Place::Unclear)),
        (
            "place Unclear, one account",
            place(Some(&account), Place::Unclear),
        ),
        ("spam folders, page of 100", role(None, FolderRole::Spam)),
    ] {
        time(name, || list(&scope, PAGE))?;
    }
    // Pages of 1000 down to row 250,000, as a reader who keeps scrolling.
    let mut cursor = None;
    let mut slowest = Duration::ZERO;
    for _ in 0..250 {
        let start = Instant::now();
        let rows = store.list_below(&all, cursor, LIST)?;
        slowest = slowest.max(start.elapsed());
        let Some(last) = rows.last() else { break };
        cursor = Some(ListCursor::below(last));
    }
    println!("slowest of 250 pages of 1000: {slowest:.2?}");
    time("page of 100 at row 250,000", || {
        store.list_below(&all, cursor, PAGE).map(|rows| rows.len())
    })?;

    whole_lists(store, &all)?;

    time("folders with unread counts", || {
        let folders = store.folders(None)?;
        Ok(folders.iter().map(|folder| folder.unread).sum::<u32>())
    })?;
    time("counts of places", || {
        let counts = store.place_counts(None)?;
        Ok(counts.iter().map(|count| count.total).sum::<u64>())
    })?;
    time("coverage of the largest account", || {
        store.coverage(&account).map(|folders| folders.len())
    })?;
    time("chats, 1000 rows", || {
        store.chats(None, LIST).map(|chats| chats.len())
    })?;

    searches::measure(store, &small)?;

    let row = store.list(&one, 1)?.remove(0);
    time("one message with its text", || {
        store.message(row.id).map(|message| message.body.len())
    })?;
    time("its analysis: read", || {
        store.pending(row.id).map(|message| message.thread.len())
    })?;
    time("waiting for analysis", || {
        store.waiting(LIST).map(|ids| ids.len())
    })?;
    time("placed by older rules, 90 days, none", || {
        let since = Utc::now() - TimeDelta::days(90);
        store.outdated(1, since, LIST).map(|ids| ids.len())
    })?;
    writes(store, &account, &all)
}

/// What a window reads when a list opens: a page, then the order of the whole
/// list, then the rows around the place where somebody scrolls to.
fn whole_lists(store: &MailStore, all: &MailScope) -> Result<(), MailError> {
    let everything = ListFilter::default();
    let since = Utc::now() - TimeDelta::days(3650);
    let chips = [
        ("everything", everything.clone()),
        (
            "with files",
            ListFilter {
                with_files: true,
                ..everything.clone()
            },
        ),
        (
            "unread newsletters",
            ListFilter {
                unread_since: Some(since),
                kinds: vec![MailKind::Newsletter, MailKind::Advert],
                ..everything.clone()
            },
        ),
    ];
    for (name, filter) in &chips {
        time(&format!("{name}: first page with its rows"), || {
            let ids = store.list_ids(all, filter, Some(PAGE))?;
            store.rows_of(&ids).map(|rows| rows.len())
        })?;
        time(&format!("{name}: order of the whole list"), || {
            store.list_ids(all, filter, None).map(|ids| ids.len())
        })?;
    }
    let ids = store.list_ids(all, &everything, None)?;
    let mut slowest = Duration::ZERO;
    for page in ids.chunks(PAGE).step_by(97) {
        let start = Instant::now();
        store.rows_of(page)?;
        slowest = slowest.max(start.elapsed());
    }
    println!("slowest page of 100 anywhere in the list: {slowest:.2?}");
    time("spam of all mailboxes, whole", || {
        let spam = MailScope::Spam { account: None };
        store
            .list_ids(&spam, &everything, None)
            .map(|ids| ids.len())
    })
}

fn writes(store: &MailStore, account: &AccountId, all: &MailScope) -> Result<(), Box<dyn Error>> {
    let folder = store.folder_with_role(account, FolderRole::Inbox)?.id;
    time("known UIDs of the largest inbox", || {
        store.known_uids(folder).map(|uids| uids.len())
    })?;
    let uids = store.known_uids(folder)?;
    let flags = |seen| uids.iter().map(|uid| (*uid, (seen, false))).collect();
    let (unread, read): (HashMap<_, _>, HashMap<_, _>) = (flags(false), flags(true));
    let start = Instant::now();
    store.reconcile_flags(folder, &uids, &unread)?;
    println!("mark {} as unread: {:.0?}", uids.len(), start.elapsed());
    let start = Instant::now();
    store.reconcile_flags(folder, &uids, &unread)?;
    println!(
        "compare {} without a change: {:.0?}",
        uids.len(),
        start.elapsed()
    );

    let slowest = thread::scope(|scope| {
        let writing = scope.spawn(|| store.reconcile_flags(folder, &uids, &read));
        let mut slowest = Duration::ZERO;
        while !writing.is_finished() {
            let start = Instant::now();
            store.list(all, PAGE)?;
            slowest = slowest.max(start.elapsed());
        }
        writing.join().map_err(|_| MailError::Interrupted)??;
        Ok::<_, MailError>(slowest)
    })?;
    println!("slowest page of 100 while all are marked as read: {slowest:.2?}");
    Ok(())
}
