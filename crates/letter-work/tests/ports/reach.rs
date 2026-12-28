//! From a decision to its messages, and what one sender costs.

use std::time::Instant;

use crate::support::*;
use letter_attention::{
    DecidedBy, History, Ledger, MessageKey, NewDecision, Observation, OrganisationId, Target,
    TextKey,
};
use letter_work::WorkStore;

fn all(store: &WorkStore, target: &Target, page: usize) -> Vec<MessageKey> {
    let mut found: Vec<MessageKey> = Vec::new();
    loop {
        let next = store.messages_of(target, found.last(), page).expect("read");
        let next = next.expect("the target leads to its messages");
        found.extend_from_slice(&next);
        if next.len() < page {
            return found;
        }
    }
}

#[test]
fn a_decision_leads_back_to_its_messages_page_by_page() {
    let store = store();
    for number in 0..30 {
        // Several of one moment, so that a page may end between them.
        let mut mail = seen(number, day(i64::from(number / 4)));
        mail.is_proven = number % 3 == 0;
        mail.prints = vec![print(["attack", "disk"][number as usize % 2])];
        if number % 5 == 0 {
            mail.address = "news@mail.host.example".into();
        }
        store.record(&mail).expect("record");
    }
    let mut other = seen(99, day(2));
    other.party = organisation("ghost.example");
    other.address = "abuse@ghost.example".into();
    store.record(&other).expect("record");
    let expected = |wanted: fn(&u32) -> bool| -> Vec<MessageKey> {
        (0..30).rev().filter(wanted).map(key).collect()
    };
    let host = Target::Organisation(OrganisationId::new("host.example"));

    for page in [1, 4, 100] {
        assert_eq!(all(&store, &host, page), expected(|_| true));
        let domain = Target::Domain("host.example".into());
        assert_eq!(all(&store, &domain, page), expected(|_| true));
        let sender = Target::Sender("News@mail.host.example".into());
        assert_eq!(
            all(&store, &sender, page),
            expected(|number| number % 5 == 0)
        );
        let text = Target::Text(vec![TextKey("disk".into()), TextKey("unknown".into())]);
        assert_eq!(all(&store, &text, page), expected(|number| number % 2 == 1));
    }
    let id = OrganisationId::new("host.example");
    store.join_domain(&id, "ghost.example").expect("join");
    assert_eq!(all(&store, &host, 7).len(), 31);
    let list = Target::Newsletter("news.host.example".into());
    assert_eq!(store.messages_of(&list, None, 9).expect("read"), None);
    let decision = NewDecision {
        by: DecidedBy::You,
        act: letter_attention::Act::Quiet,
        target: list,
    };
    store.decide(day(9), &decision).expect("decide");
}

/// Marked as a provider by one mail about an own server or by the third other
/// one, never by a single notice.
#[test]
fn a_single_infrastructure_mail_makes_no_provider() {
    let provides = |mails: &[(bool, bool)]| {
        let store = store();
        for (number, (is_infrastructure, names_mine)) in (0..).zip(mails) {
            let mail = Observation {
                is_infrastructure: *is_infrastructure,
                names_mine: *names_mine,
                ..seen(number, day(i64::from(number)))
            };
            store.record(&mail).expect("record");
        }
        let organisation = store.organisation("host.example").expect("read");
        organisation.is_some_and(|organisation| organisation.sends_infrastructure)
    };
    assert!(!provides(&[(true, false), (false, true), (true, false)]));
    assert!(provides(&[(true, true)]));
    assert!(provides(&[(true, false); 3]));
}

/// Such a sender is asked about at every mail while a mailbox is read.
#[test]
fn a_sender_with_much_mail_is_answered_from_the_counts() {
    let folder = tempfile::tempdir().expect("folder");
    let store = WorkStore::open(&folder.path().join("work.sqlite3"), folder.path());
    let store = store.expect("open");
    store.record(&seen(0, day(0))).expect("record");
    let lines = rusqlite::Connection::open(folder.path().join("work.sqlite3")).expect("open");
    lines
        .execute_batch(
            "WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM numbers
                 WHERE n < 160000)
             INSERT INTO observations(message, at, origin, party, address, is_proven, hop,
                 is_infrastructure, names_mine)
             SELECT 'many ' || n, at + n * 216000, origin, party, address, n % 2, hop, 0, 0
             FROM numbers, observations WHERE observations.id = 1;",
        )
        .expect("many mails");

    let start = Instant::now();
    for step in 1..=20 {
        // In the middle of a span as well as at its end.
        let before = hour(step * 470 + 1);
        let party = store.party(&host(), before).expect("read");
        let address = store.address("abuse@host.example", before).expect("read");
        let expected = u32::try_from((step * 470 + 1) * 3_600_000 / 216_000).expect("small");
        for sender in [party, address] {
            assert!(sender.count.abs_diff(expected) <= 1, "{sender:?}");
            assert!(sender.proven.abs_diff(expected / 2) <= 2);
            assert_eq!(sender.first_seen, Some(day(0)));
            assert_eq!(sender.networks[0].1, sender.count);
            assert_eq!(sender.networks[0].3, sender.last_seen.expect("seen"));
        }
    }
    // Counting every line took two seconds here.
    assert!(start.elapsed().as_millis() < 1_000, "{:?}", start.elapsed());
}
