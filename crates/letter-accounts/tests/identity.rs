//! My addresses, their proposals, and the names of result servers.

use letter_accounts::{
    Account, AddressProposals, IdentityError, LearntResults, OwnAddress, ResultServerSurvey,
};
use letter_core::{Address, Hop, MessageContent, TraceLine};

fn account(address: &str) -> Account {
    Account::from_address("Mira Sol", address).expect("an account")
}

fn own(text: &str, name: &str) -> OwnAddress {
    OwnAddress {
        name: name.into(),
        ..OwnAddress::new(text).expect("an address")
    }
}

#[test]
fn a_single_address_has_its_own_identity_within_an_own_domain() {
    let mut account = account("Mira@firm.example");
    account.signature = "Mira".into();
    account
        .set_address(own("*@firm.example", "Firm"))
        .expect("added");
    let mut billing = own("billing@firm.example", "Billing");
    billing.signature = Some("The billing team".into());
    account.set_address(billing).expect("added");

    let identity = |email: &str| {
        account
            .identity_of(email)
            .map(|own| (own.email, own.name, own.signature))
    };
    let expected = |email: &str, name: &str, signature: &str| {
        Some((email.to_owned(), name.to_owned(), signature.to_owned()))
    };
    assert_eq!(
        identity("MIRA@firm.example"),
        expected("Mira@firm.example", "Mira Sol", "Mira")
    );
    assert_eq!(
        identity("Billing@firm.example"),
        expected("billing@firm.example", "Billing", "The billing team")
    );
    assert_eq!(
        identity("any@firm.example"),
        expected("any@firm.example", "Firm", "Mira")
    );
    assert_eq!(identity("any@mail.firm.example"), None);

    let patterns: Vec<_> = account
        .own_addresses()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        patterns,
        [
            "mira@firm.example",
            "*@firm.example",
            "billing@firm.example"
        ]
    );
}

#[test]
fn a_pattern_that_would_cover_strangers_is_refused() {
    for (typed, domain) in [("*@Gmail.com", "gmail.com"), ("*@ukr.net", "ukr.net")] {
        assert_eq!(
            OwnAddress::new(typed),
            Err(IdentityError::SharedDomain(domain.into()))
        );
    }
    for wrong in [
        "",
        "*@",
        "*",
        "*@example",
        "*@*.example.com",
        "sales*@example.com",
    ] {
        assert!(
            matches!(
                OwnAddress::new(wrong),
                Err(IdentityError::InvalidPattern(_))
            ),
            "{wrong}"
        );
    }
    assert_eq!(
        account("mira@example.com").set_address(own("MIRA@example.com", "")),
        Err(IdentityError::MainAddress("mira@example.com".into()))
    );
}

fn received(delivered_to: &[&str], to: &[&str]) -> MessageContent {
    let addresses = |emails: &[&str]| {
        emails
            .iter()
            .map(|email| Address::new("", *email))
            .collect()
    };
    MessageContent {
        from: addresses(&["shop@example.net"]),
        delivered_to: delivered_to
            .iter()
            .map(|email| (*email).to_owned())
            .collect(),
        to: addresses(to),
        ..MessageContent::default()
    }
}

#[test]
fn addresses_the_mail_came_to_are_proposed_until_answered() {
    let mut seen = AddressProposals::default();
    for _ in 0..3 {
        seen.observe_received(&received(
            &["info@firm.example", "info@firm.example", "mira@example.com"],
            &["friend@example.org", "mira@example.com"],
        ));
        seen.observe_received(&received(&["work@example.com"], &["mira+shop@example.com"]));
        let mut spam = received(&["forged@example.com"], &[]);
        spam.flagged_as_spam = true;
        seen.observe_received(&spam);
        let mut list = received(&[], &["everyone@lists.example"]);
        list.bulk.list_id = Some("everyone.lists.example".into());
        seen.observe_received(&list);
    }
    seen.observe_received(&received(&["once@example.com", "not an address"], &[]));
    seen.observe_sent(&MessageContent {
        from: vec![Address::new("Mira", "Studio@firm.example")],
        ..MessageContent::default()
    });

    let mut mira = account("mira@example.com");
    let work = account("work@example.com");
    let proposed = |mira: &Account| -> Vec<_> {
        seen.for_account(mira, &[mira.clone(), work.clone()])
            .into_iter()
            .map(|proposal| (proposal.email, proposal.delivered, proposal.sent))
            .collect()
    };
    assert_eq!(
        proposed(&mira),
        [
            ("info@firm.example".to_owned(), 3, 0),
            ("mira+shop@example.com".to_owned(), 3, 0),
            ("studio@firm.example".to_owned(), 0, 1),
        ]
    );

    mira.set_address(own("info@firm.example", ""))
        .expect("added");
    mira.decline_address("Mira+Shop@example.com");
    assert_eq!(proposed(&mira), [("studio@firm.example".to_owned(), 0, 1)]);
}

fn hop(by: &str, from: Option<&str>, address: &str) -> TraceLine {
    TraceLine::Received(Hop {
        by: Some(by.into()),
        from: from.map(Into::into),
        address: address.parse().ok(),
        at: None,
    })
}

fn results(value: &str) -> TraceLine {
    TraceLine::Results(value.into())
}

fn survey(messages: usize, trace: impl Fn(usize) -> Vec<TraceLine>) -> Option<LearntResults> {
    let mut survey = ResultServerSurvey::default();
    for index in 0..messages {
        survey.observe(&trace(index));
    }
    survey.outcome()
}

#[test]
fn the_names_of_the_own_server_are_learnt_and_not_those_of_senders() {
    let trace = |index: usize| {
        let mut trace = vec![
            hop("store.uni.example", None, ""),
            hop("store.uni.example", Some("mx.uni.example"), "10.0.0.4"),
            hop("mx.uni.example", Some("out.example.net"), "192.0.2.7"),
            results("SPF.uni.example 1; spf=pass smtp.mailfrom=example.net"),
            results("dkim.uni.example; dkim=pass header.d=example.net"),
            hop("out.example.net", Some("pc"), "192.0.2.9"),
            results("mx.example.net; dkim=pass header.d=example.net"),
        ];
        if index.is_multiple_of(3) {
            trace.insert(5, results("forged.example; dkim=pass"));
        }
        trace
    };

    assert_eq!(survey(99, trace), None);
    let learnt = survey(100, trace).expect("enough mail");
    assert_eq!(learnt.servers, ["dkim.uni.example", "spf.uni.example"]);
    assert!(!learnt.writes_none);

    let mut account = account("mira@uni.example");
    account.learn_results(learnt);
    assert_eq!(account.result_servers.len(), 2);
}

#[test]
fn a_server_without_results_is_noticed_although_senders_write_some() {
    let border = || hop("mx.firm.example", Some("out.example.net"), "192.0.2.7");
    let below = || hop("out.example.net", Some("pc"), "192.0.2.9");

    let silent = |index: usize| {
        let mut trace = vec![border()];
        if index.is_multiple_of(2) {
            trace.push(results("mx.firm.example; dkim=pass"));
        }
        trace.extend([below(), results("mx.example.net; dkim=pass")]);
        trace
    };
    let expected = |writes_none| {
        Some(LearntResults {
            servers: Vec::new(),
            writes_none,
        })
    };
    assert_eq!(survey(100, silent), expected(true));

    let only_spf = |_| vec![border(), TraceLine::Spf("pass".into()), below()];
    assert_eq!(survey(100, only_spf), expected(false));

    // Mail from inside says nothing: nobody checks it.
    let local = |_| vec![hop("mx.firm.example", None, "")];
    assert_eq!(survey(200, local), None);
}
