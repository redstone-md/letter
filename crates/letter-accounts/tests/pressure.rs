//! Hostile mail, typing mistakes and several writers at once.

use std::{fs, path::PathBuf, thread};

use letter_accounts::{
    Account, AccountRepository, AddressProposals, IdentityError, OwnAddress, ResultServerSurvey,
};
use letter_core::{Address, Hop, MessageContent, TraceLine};

fn account(address: &str) -> Account {
    Account::from_address("Mira Sol", address).expect("an account")
}

#[test]
fn several_writers_do_not_lose_each_others_accounts() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("writers.toml");
    if path.exists() {
        fs::remove_file(&path).expect("the file of an earlier run goes");
    }
    let repository = AccountRepository::new(path);
    let writers: Vec<_> = (0..8)
        .map(|index| {
            let repository = repository.clone();
            thread::spawn(move || {
                repository
                    .save(account(&format!("user{index}@example.com")))
                    .map(drop)
            })
        })
        .collect();
    for writer in writers {
        writer.join().expect("no panic").expect("saved");
    }
    assert_eq!(repository.list().expect("loads").len(), 8);

    // What is learnt in the background joins what the user chose meanwhile.
    let id = account("user3@example.com").id;
    let mut chosen = account("user3@example.com");
    chosen
        .set_address(OwnAddress::new("sales@firm.example").expect("an address"))
        .expect("added");
    let chosen = repository.save(chosen).expect("saved");
    let learnt = repository
        .update(&id, |account| account.writes_no_results = true)
        .expect("saved")
        .expect("the account exists");
    assert_eq!(learnt.addresses, chosen.addresses);
    assert!(repository.list().expect("loads").contains(&learnt));

    repository.remove(&id).expect("removed");
    let gone = repository.update(&id, |_| {}).expect("nothing to save");
    assert_eq!(gone, None, "a removed account does not come back");
}

#[test]
fn a_flood_of_invented_recipients_does_not_hide_the_addresses_in_use() {
    let received = |email: String| MessageContent {
        delivered_to: vec![email],
        ..MessageContent::default()
    };
    let mut seen = AddressProposals::default();
    for index in 0..2_500 {
        seen.observe_received(&received(format!("random{index}@firm.example")));
    }
    for _ in 0..3 {
        seen.observe_received(&received("sales@firm.example".into()));
    }
    seen.observe_sent(&MessageContent {
        from: vec![Address::new("Mira", "studio@firm.example")],
        ..MessageContent::default()
    });

    let account = account("mira@example.com");
    let proposed: Vec<_> = seen
        .for_account(&account, std::slice::from_ref(&account))
        .into_iter()
        .map(|proposal| proposal.email)
        .collect();
    assert_eq!(proposed, ["sales@firm.example", "studio@firm.example"]);
}

#[test]
fn an_address_that_can_never_match_is_refused() {
    for wrong in [
        "<sales@firm.example>",
        "sales@firm.example,info@firm.example",
        "sales@firm.example;",
        "sales@firm..example",
        "*@firm.example,",
    ] {
        assert!(
            matches!(
                OwnAddress::new(wrong),
                Err(IdentityError::InvalidPattern(_))
            ),
            "{wrong}"
        );
    }
    assert!(OwnAddress::new("o'neil+shop@firm.example").is_ok());
}

#[test]
fn the_way_inside_the_provider_is_not_taken_for_the_border() {
    let hop = |by: &str, from: &str, address: &str| {
        TraceLine::Received(Hop {
            by: Some(by.into()),
            from: Some(from.into()),
            address: address.parse().ok(),
            at: None,
        })
    };
    for inside in [
        hop("store.uni.example", "mx.uni.example", "::ffff:10.0.0.4"),
        hop("store.uni.example", "mx.uni.example", "100.64.0.4"),
        hop("store.uni.example", "mx.uni.example", "fe80::4"),
        hop("mx.uni.example", "localhost", ""),
    ] {
        let trace = [
            inside.clone(),
            hop("mx.uni.example", "out.example.net", "192.0.2.7"),
            TraceLine::Results("mx.uni.example; dkim=pass header.d=example.net".into()),
            hop("out.example.net", "pc", "192.0.2.9"),
        ];
        let mut survey = ResultServerSurvey::default();
        for _ in 0..100 {
            survey.observe(&trace);
        }
        let learnt = survey.outcome().expect("enough mail");
        assert_eq!(learnt.servers, ["mx.uni.example"], "{inside:?}");
        assert!(!learnt.writes_none);
    }
}
