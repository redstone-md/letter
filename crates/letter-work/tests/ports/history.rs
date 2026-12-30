//! Mail may be read in any order and must lead to the same answers.

use std::collections::BTreeMap;

use crate::support::*;
use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Figure, History, Ledger, MessageKey, Observation, TextKey, TextPrint, Unit,
};
use letter_work::WorkStore;

/// What the rules would conclude from the history for one message.
fn answer(store: &WorkStore, message: &Observation) -> [bool; 7] {
    let at = message.at;
    let party = store.party(&message.party, at).expect("party");
    let address = store.address(&message.address, at).expect("address");
    let long = |first: Option<DateTime<Utc>>, last: Option<DateTime<Utc>>| {
        first
            .zip(last)
            .is_some_and(|(first, last)| last - first >= TimeDelta::days(14))
    };
    let network = party
        .networks
        .iter()
        .any(|(_, count, first, last)| *count >= 3 && long(Some(*first), Some(*last)));
    let is_known_text = message
        .prints
        .iter()
        .any(|print| store.text(&print.key, at).expect("text").is_some());
    [
        party.count > 0,
        address.count > 0,
        party.proven > 0,
        party.proven >= 3 && long(party.first_proven, party.last_proven),
        network,
        party.written_to > 0,
        is_known_text,
    ]
}

/// Three senders, some without proof, few texts, and answers of the user.
fn mailbox() -> Vec<Observation> {
    (0..240)
        .map(|number| {
            let mut mail = seen(number, hour(i64::from(number) * 7));
            mail.address = format!("person{}@host.example", number % 5);
            mail.is_proven = number % 3 == 0;
            mail.hop = Some([192, 0, 2 + (number % 4) as u8, 9].into());
            mail.prints = vec![print(&format!("text {}", number % 17))];
            if number % 40 == 17 {
                mail.written_to = vec!["Person1@mail.host.example".into()];
            } else if number % 2 == 0 {
                mail.party = organisation(["a.example", "b.example"][number as usize / 2 % 2]);
            }
            mail
        })
        .collect()
}

#[test]
fn every_order_of_reading_leads_to_the_same_answers() {
    let mails = mailbox();
    let by_key: BTreeMap<_, _> = mails.iter().map(|mail| (mail.key.clone(), mail)).collect();
    let mut expected: Option<BTreeMap<MessageKey, [bool; 7]>> = None;
    // 77 has no common divisor with 240, so it visits all in a wild order.
    let orders: [fn(usize) -> usize; 3] = [|n| n, |n| 239 - n, |n| n * 77 % 240];
    for order in orders {
        let store = store();
        let mut answers = BTreeMap::new();
        let mut repeated = 0;
        for mail in (0..mails.len()).map(|number| &mails[order(number)]) {
            answers.insert(mail.key.clone(), answer(&store, mail));
            let recorded = store.record(mail).expect("record");
            assert!(recorded.is_new);
            for key in recorded.affected {
                repeated += 1;
                assert!(by_key[&key].at > mail.at);
                answers.insert(key.clone(), answer(&store, by_key[&key]));
            }
        }
        // The user's own mail is not judged.
        answers.retain(|key, _| by_key[key].written_to.is_empty());
        assert!(
            repeated < mails.len() * 7,
            "{repeated} messages judged again"
        );
        assert_eq!(*expected.get_or_insert_with(|| answers.clone()), answers);
    }
}

#[test]
fn a_question_excludes_its_own_moment() {
    let store = store();
    store.record(&seen(1, day(0))).expect("record");
    let mut unproven = seen(2, day(3));
    unproven.is_proven = false;
    unproven.hop = Some("::ffff:192.0.2.77".parse().expect("address"));
    store.record(&unproven).expect("record");

    let before = store.party(&host(), day(3)).expect("history");
    assert_eq!((before.count, before.proven), (1, 1));
    let after = store
        .party(&host(), DateTime::<Utc>::MAX_UTC)
        .expect("history");
    assert_eq!((after.count, after.proven), (2, 1));
    assert_eq!(
        (after.first_seen, after.last_seen),
        (Some(day(0)), Some(day(3)))
    );
    assert_eq!(after.last_proven, Some(day(0)));
    let network = "192.0.2.0".parse().expect("network");
    assert_eq!(after.networks, [(network, 2, day(0), day(3))]);
}

#[test]
fn a_message_teaches_once_and_never_loses_its_text() {
    let store = store();
    let headers = seen(1, day(0));
    let mut full = headers.clone();
    full.prints = vec![print("attack")];

    assert!(store.record(&headers).expect("record").is_new);
    assert!(!store.record(&full).expect("record").is_new);
    // mail.db was rebuilt and begins with the headers again.
    assert!(!store.record(&headers).expect("record").is_new);

    let text = store.text(&TextKey("attack".into()), day(1)).expect("text");
    let text = text.expect("known");
    assert_eq!((text.count, text.first_seen), (1, day(0)));
    assert_eq!(text.print, print("attack"));
    assert_eq!(store.party(&host(), day(1)).expect("history").count, 1);
}

/// The first mail came before the names of the servers were known.
#[test]
fn a_confirmed_mail_teaches_what_an_unconfirmed_one_could_not() {
    let store = store();
    let confirmed = TextPrint {
        units: vec![Unit(1, 2)],
        ..print("attack")
    };
    let units = || {
        let texts = store.texts_of(&host(), day(9), 5).expect("texts");
        texts[0].print.units.clone()
    };
    for (number, print) in [(1, print("attack")), (2, confirmed), (3, print("attack"))] {
        let mut mail = seen(number, day(i64::from(number)));
        mail.prints = vec![print];
        store.record(&mail).expect("record");
    }
    assert_eq!(units(), [Unit(1, 2)]);
}

#[test]
fn the_most_frequent_texts_come_first() {
    let store = store();
    for (number, text) in [(1, "down"), (2, "attack"), (3, "attack"), (4, "later")] {
        let mut mail = seen(number, day(i64::from(number)));
        mail.prints = vec![print(text)];
        store.record(&mail).expect("record");
    }

    let texts = store.texts_of(&host(), day(4), 5).expect("texts");
    let found: Vec<_> = texts
        .iter()
        .map(|text| (text.print.key.0.as_str(), text.count))
        .collect();
    assert_eq!(found, [("attack", 2), ("down", 1)]);
    assert_eq!(store.texts_of(&host(), day(4), 1).expect("texts").len(), 1);
}

#[test]
fn figures_come_back_from_the_newest_mails_that_had_any() {
    let store = store();
    let figure = |value| Figure {
        place: u32::MAX,
        value,
    };
    for (number, values) in [vec![1, -2], vec![], vec![i64::MIN], vec![4]]
        .iter()
        .enumerate()
    {
        let number = u32::try_from(number).expect("small");
        let mut mail = seen(number, day(i64::from(number)));
        mail.figures = values.iter().copied().map(figure).collect();
        store.record(&mail).expect("record");
    }
    // Read again with less, a mail keeps what it had.
    store.record(&seen(2, day(2))).expect("record");

    let found = |before, limit| store.figures_of(&host(), before, limit).expect("figures");
    assert_eq!(
        found(day(3), 9),
        [vec![figure(i64::MIN)], vec![figure(1), figure(-2)]]
    );
    assert_eq!(found(day(9), 1), [[figure(4)]]);
}

#[test]
fn writing_to_a_person_is_writing_to_the_organisation() {
    let store = store();
    let mut sent = seen(1, day(0));
    sent.party = organisation("example.com");
    sent.written_to = vec!["Eva@Support.host.example".into(), "max@host.example".into()];
    store.record(&sent).expect("record");

    let written = |party| store.party(&party, day(1)).expect("history").written_to;
    assert_eq!(written(host()), 1);
    assert_eq!(written(organisation("st.example")), 0);
    assert_eq!(written(organisation("example.com")), 0);
    let person = store
        .address("eva@support.host.example", day(1))
        .expect("history");
    assert_eq!((person.written_to, person.count), (1, 0));
}

#[test]
fn joined_domains_are_counted_together_until_they_are_parted() {
    let store = store();
    store.record(&seen(1, day(0))).expect("record");
    let mut other = seen(2, day(1));
    other.party = organisation("abuse-desk.example");
    other.is_infrastructure = true;
    other.names_mine = true;
    store.record(&other).expect("record");
    let count = |domain| {
        store
            .party(&organisation(domain), day(9))
            .expect("history")
            .count
    };
    assert_eq!((count("host.example"), count("abuse-desk.example")), (1, 1));

    let id = letter_attention::OrganisationId::new("host.example");
    store.join_domain(&id, "Abuse-Desk.example.").expect("join");

    assert_eq!((count("host.example"), count("abuse-desk.example")), (2, 2));
    let mut joined = store
        .organisation("abuse-desk.example")
        .expect("read")
        .expect("found");
    assert_eq!(joined.id, id);
    assert!(joined.sends_infrastructure);
    assert_eq!(joined.domains, ["host.example", "abuse-desk.example"]);
    assert_eq!(store.organisations().expect("list"), [joined.clone()]);

    joined.domains.pop();
    store.save_organisation(&joined).expect("save");
    assert_eq!((count("host.example"), count("abuse-desk.example")), (1, 1));
}
